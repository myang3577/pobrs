//! Calculation environment (`calcs.initEnv` in `Modules/CalcSetup.lua`).

mod boss_skill;
mod condition_effects;
mod config_effects;
#[cfg(test)]
mod config_mods_tests;
pub(super) mod effect_names;
mod full_dps_store;
pub(super) mod granted_skills;
mod items;
mod keystones;
mod passive_tree;
pub(super) mod slot_mods;
mod sockets;
#[cfg(test)]
pub(super) mod test_env;
pub(super) mod weapon_conditions;

pub use items::equipment_slot_available;
pub(super) use items::gem_game_ids;
pub(super) use sockets::socket_color_mods;

use std::cell::OnceCell;
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use pob_core::build_xml::{BuildDocument, NodeOverride, TreeSpec};
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, StoreState};
use pob_core::{CalcMode, Game};
use pob_data_gen::constants::{Poe1Constants, register_high_precision_mods};
use pob_data_gen::game_data::{ConfigMods, GameDataBundle};
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeClass, TreeNode};

use super::Poe1GameData;
use super::buffs::enemy::ailments::SkillAilments;
use super::buffs::flasks;
use super::buffs::gems::guardian::GuardianEffects;
use super::buffs::gems::minion_buffs::MinionBuff;
use super::cluster;
use super::config::Config;
use super::constants;
use super::enemy::{self, Enemy};
use super::error::CalcError;
use super::gear::weapon::WeaponData;
use super::gear::{self, SlotItem};
use crate::item::ItemBases;
use crate::item::ParsedItem;
use crate::mod_parser::{parse_line, parse_stats_strings};
use granted_skills::GrantedSkill;
use items as setup_items;
use items::usable_items;
pub(super) use passive_tree::is_jewel_line;
use passive_tree::{Conquests, RadiusJewels};
pub use passive_tree::{
    TimelessConqueror, TimelessJewelKind, TimelessModRef, TimelessNodeChange, TimelessScanError,
    TimelessSeedNode, TimelessSeedScan, TreeGeometry, passive_tree_annotations,
    timeless_jewel_kind, timeless_jewel_kinds, timeless_radius_nodes, timeless_radius_nodes_with,
};

pub(super) use full_dps_store::FullDpsPlayerStore;
pub(super) use items::is_for_sockets;

/// Keystone that gives the bonuses of the shield to the minions.
pub(super) const NECROMANTIC_AEGIS: &str = "Necromantic Aegis";

/// Everything the calculation stages read.
pub(super) struct Env<'a> {
    pub(super) db: ModDB<'a>,
    /// Setup-cached player modifiers (`CalcSetup.lua:602-699`), kept with empty state so the Full
    /// DPS pass can layer runtime modifiers on top of it as a separate `MORE` rounding boundary.
    pub(super) cached_db: ModDB<'static>,
    pub(super) enemy_db: ModDB<'static>,
    pub(super) config: Config,
    pub(super) enemy_level: u32,
    pub(super) enemy: Enemy,
    pub(super) class_id: u32,
    /// Strength, dexterity, and intelligence of the class.
    pub(super) class_attributes: [f64; 3],
    pub(super) gear: Vec<SlotItem>,
    /// Effects that the calculation includes.
    pub(super) mode: CalcMode,
    pub(super) doc: &'a BuildDocument,
    pub(super) data: &'a GameDataBundle,
    /// Item parser input.
    pub(super) parse_options: Arc<ItemBases>,
    pub(super) constants: &'a Poe1Constants,
    /// Facts about the active skills that the enemy ailments read.
    pub(super) skill_ailments: SkillAilments,
    /// `EnemyModifier` modifiers of the player that the enemy has (`appliedEnemyModifiers`).
    pub(super) applied_enemy_modifiers: Vec<Mod>,
    /// Active life and mana flasks applied after buffs and auras (`CalcPerform.lua:3219`).
    pub(super) flask_recoveries: flasks::PendingFlaskRecoveries,
    /// Buffs and auras of the player's skills that affect minions (`minionBuffs`).
    pub(super) minion_buffs: Vec<MinionBuff>,
    /// Modifiers that the spectres of the player give to its minions.
    pub(super) spectre_mods: Vec<Mod>,
    /// Effects of the items of the Animated Guardian.
    pub(super) guardian: Option<GuardianEffects>,
    /// Mana and life that each skill reserves, by skill name.
    pub(super) skill_reservations: BTreeMap<String, super::buffs::reservation::SkillReservation>,
    /// Skills that items and passives grant.
    pub(super) granted_skills: Vec<GrantedSkill>,
    /// Names of the keystones that the player has (`keystonesAdded`).
    pub(super) keystones: Vec<String>,
    /// Whether the actor is a minion of the player.
    pub(super) is_minion: bool,
}

impl Env<'_> {
    /// Returns the item in a slot.
    pub(super) fn item(&self, slot: &str) -> Option<&SlotItem> {
        self.gear.iter().find(|item| item.slot == slot)
    }

    /// The weapon in the off hand, or the main hand weapon that counts as dual wielding.
    pub(super) fn off_hand_weapon(&self) -> Option<&WeaponData> {
        let both_hands = self
            .item("Weapon 1")
            .and_then(|item| item.off_weapon.as_ref());
        both_hands.or_else(|| self.item("Weapon 2")?.weapon.as_ref())
    }

    /// Returns a two-layer player modifier view for the Full DPS (`CALCULATOR`) pass.
    pub(super) fn full_dps_player_store(&self) -> FullDpsPlayerStore<'_> {
        FullDpsPlayerStore::new(&self.db, &self.cached_db)
    }
}

pub(super) fn active_spec(doc: &BuildDocument) -> Option<&TreeSpec> {
    let one_based = usize::try_from(doc.active_spec).ok()?;
    let selected = one_based.checked_sub(1).and_then(|pos| doc.specs.get(pos));
    selected.or_else(|| doc.specs.first())
}

fn find_class<'a>(
    tree: &'a PassiveTreeData,
    spec: &TreeSpec,
    doc: &BuildDocument,
) -> Result<&'a TreeClass, CalcError> {
    let by_id = spec
        .class_id
        .and_then(|id| tree.classes.iter().find(|class| class.id == id));
    let name = doc.meta.class_name.as_deref();
    let by_name = name.and_then(|n| tree.classes.iter().find(|class| class.name == n));
    by_id
        .or(by_name)
        .ok_or_else(|| CalcError::UnknownClass(name.unwrap_or_default().to_owned()))
}

fn add_lines(db: &mut ModDB<'_>, stats: &[String], source: &str) {
    for m in parse_stats_strings(stats, source) {
        db.add_mod(m);
    }
}

/// Parses the modifiers of one passive node (`node.modList`).
fn node_mods(node: &TreeNode, replaced: Option<&NodeOverride>) -> Vec<Mod> {
    let source = format!("Tree:{}", node.name);
    if let Some(over) = replaced {
        // Tattoos replace the node text.
        return parse_stats_strings(&over.lines, &source);
    }
    if matches!(node.kind, NodeKind::ClassStart | NodeKind::AscendancyStart) {
        return Vec::new();
    }
    parse_stats_strings(&node.stats, &source)
}

/// True when an allocated node grants the `Ring 3` slot (`CalcSetup.lua:825`).
fn tree_allows_third_ring(tree: &PassiveTreeData, spec: &TreeSpec) -> bool {
    spec.nodes
        .iter()
        .filter_map(|id| tree.node(*id))
        .any(|node| {
            let replaced = spec.overrides.iter().find(|over| over.node_id == node.id);
            node_mods(node, replaced)
                .iter()
                .any(|m| m.name == "AdditionalRingSlot")
        })
}

/// Adds the modifiers of the allocated nodes, changed by the jewels with a radius.
fn add_nodes(
    db: &mut ModDB<'_>,
    tree: &PassiveTreeData,
    spec: &TreeSpec,
    mut radius: RadiusJewels,
    conquests: &Conquests,
    data: &GameDataBundle,
) {
    let through_jewels =
        |radius: &mut RadiusJewels, node: &TreeNode, allocated: bool, state: &StoreState| {
            let replaced = spec.overrides.iter().find(|over| over.node_id == node.id);
            let mods =
                conquests.apply_node(data, node, node_mods(node, replaced), replaced.is_some());
            let conquered = conquests.is_conquered(node.id);
            radius.apply_node(node, mods, allocated, replaced.is_some(), conquered, state)
        };
    for node in spec.nodes.iter().filter_map(|id| tree.node(*id)) {
        for m in through_jewels(&mut radius, node, true, &db.state) {
            db.add_mod(m);
        }
    }
    // Unallocated nodes in range only count towards the jewels. Timeless jewels still conquer
    // them, so a jewel that grants unallocated nodes sees the conquered stats.
    for node in radius
        .extra_nodes(|id| spec.nodes.contains(&id))
        .into_iter()
        .filter_map(|id| tree.node(id))
    {
        through_jewels(&mut radius, node, false, &db.state);
    }
    for m in radius.finish() {
        db.add_mod(m);
    }
}

/// Adds the stats of the selected mastery effects of allocated mastery nodes.
fn add_masteries(db: &mut ModDB<'_>, tree: &PassiveTreeData, spec: &TreeSpec) {
    for (node_id, effect_id) in &spec.mastery_effects {
        // A Runegraft or tattoo override replaces the selected effect text.
        let overridden = spec.overrides.iter().any(|over| over.node_id == *node_id);
        let node = spec.nodes.contains(node_id).then(|| tree.node(*node_id));
        let (Some(Some(node)), false) = (node, overridden) else {
            continue;
        };
        if let Some(stats) = tree.mastery_effect_stats(*effect_id) {
            add_lines(db, stats, &format!("Tree:{}", node.name));
        }
    }
}

/// Type name of an allocated mastery. Only Runegrafts replace masteries, and upstream names every
/// one of them `Runegraft Mastery` (`TattooPassives.lua`, `PassiveSpec:ReplaceNode`).
fn mastery_type<'a>(node: &'a TreeNode, spec: &TreeSpec) -> &'a str {
    if spec.overrides.iter().any(|over| over.node_id == node.id) {
        "Runegraft Mastery"
    } else {
        node.name.as_str()
    }
}

fn add_tree_multipliers(db: &mut ModDB<'_>, tree: &PassiveTreeData, spec: &TreeSpec) {
    let (mut notables, mut keystones, mut masteries, mut life_masteries) = (0u32, 0u32, 0u32, 0u32);
    let mut mastery_types: HashSet<&str> = HashSet::new();
    for node in spec.nodes.iter().filter_map(|id| tree.node(*id)) {
        match node.kind {
            NodeKind::Notable => notables += 1,
            NodeKind::Keystone => keystones += 1,
            // Upstream de-allocates masteries without a selected effect.
            NodeKind::Mastery if spec.mastery_effects.iter().any(|(n, _)| *n == node.id) => {
                masteries += 1;
                let name = mastery_type(node, spec);
                mastery_types.insert(name);
                if name == "Life Mastery" {
                    life_masteries += 1;
                }
            }
            _ => {}
        }
    }
    for (name, count) in [
        ("AllocatedNotable", notables),
        ("AllocatedKeystone", keystones),
        ("AllocatedMastery", masteries),
        ("AllocatedLifeMastery", life_masteries),
    ] {
        if count > 0 {
            db.add_mod(Mod::number(
                &format!("Multiplier:{name}"),
                ModType::Base,
                f64::from(count),
            ));
        }
    }
    if !mastery_types.is_empty() {
        db.add_mod(Mod::number(
            "Multiplier:AllocatedMasteryType",
            ModType::Base,
            f64::from(u32::try_from(mastery_types.len()).unwrap_or(u32::MAX)),
        ));
    }
}

/// Sets the conditions of the class starts that the allocated nodes connect to.
fn add_class_start_conditions(db: &mut ModDB<'_>, tree: &PassiveTreeData, spec: &TreeSpec) {
    for class in &tree.classes {
        let Some(start) = cluster::class_start_id(tree, class) else {
            continue;
        };
        let connected = spec
            .nodes
            .iter()
            .filter_map(|id| tree.node(*id))
            .filter(|node| node.kind == NodeKind::Normal)
            .any(|node| node.out_edges.contains(&start) || node.in_edges.contains(&start));
        if connected {
            let condition = format!("ConnectedTo{}Start", class.name);
            db.state.set_condition(&condition, true);
        }
    }
}

/// Adds the custom modifiers of the config set (`ConfigTab:BuildModList`). Lines that the parser
/// cannot fully read are ignored.
fn add_custom_mods(db: &mut ModDB<'_>, config: &Config) {
    for line in config.custom_mods() {
        let result = parse_line(&line).with_source("Config:Custom");
        if result.is_complete() {
            for m in result.mods {
                db.add_mod(m);
            }
        }
    }
}

/// Sets a condition of the enemy, also for player queries that have no link to the enemy.
pub(super) fn set_enemy_condition(
    (db, enemy_db): (&mut ModDB<'_>, &mut ModDB<'_>),
    condition: &str,
) {
    enemy_db.state.set_condition(condition, true);
    db.state.set_condition(&format!("Enemy{condition}"), true);
}

fn apply_config(db: &mut ModDB<'_>, enemy_db: &mut ModDB<'_>, config: &Config) {
    // Boss configurations count as unique enemies (`ConfigOptions.lua:2151,2185,2218`).
    let effective = enemy_db.get_condition("Effective", &EvalConfig::default());
    let boss = config.text("enemyIsBoss").unwrap_or("Pinnacle");
    if effective && matches!(boss, "Boss" | "Pinnacle" | "Uber") {
        set_enemy_condition((db, enemy_db), "RareOrUnique");
    }
    if effective && matches!(boss, "Pinnacle" | "Uber") {
        set_enemy_condition((db, enemy_db), "PinnacleBoss");
    }
    // A rare or unique target satisfies `while a Rare or Unique Enemy is Nearby` as well.
    if enemy_db.get_condition("RareOrUnique", &EvalConfig::default()) {
        set_enemy_condition((db, enemy_db), "NearbyRareOrUniqueEnemy");
    }
}

/// Pinnacle bosses give a high warcry power.
fn add_pinnacle_boss(db: &mut ModDB<'_>, config: &Config) {
    if config.text("enemyIsBoss").unwrap_or("Pinnacle") != "None" {
        db.add_mod(Mod::number("WarcryPower", ModType::Base, 20.0).with_source("Boss"));
        db.state.set_multiplier("EnemyPower", 20.0);
    }
}

fn add_infinite_warcry_power(db: &mut ModDB<'_>) {
    if db.flag(&["WarcryInfinitePower"], &EvalConfig::default()) {
        db.add_mod(Mod::number("WarcryPower", ModType::Override, 999_999.0));
        db.state.set_multiplier("WarcryPower", 999_999.0);
    }
}

/// Scales the modifiers of the equipped items that other items and passives strengthen.
fn scale_bonuses(db: &ModDB<'_>, item_entries: &mut [(SlotItem, ParsedItem, Vec<Mod>)]) {
    let adorned_inc = item_entries
        .iter()
        .filter_map(|(_, _, mods)| setup_items::jewel_data(mods, "corruptedMagicJewelIncEffect"))
        .sum();
    gear::apply_jewel_scaling(db, item_entries, adorned_inc);
    gear::apply_bonus_effects(db, item_entries);
}

/// Builds the setup-cached player modifier prefix (`CalcSetup.lua:602-699`): base constants,
/// bandit, pantheons, custom modifiers, and config inputs.
fn build_cached_player_db(
    doc: &BuildDocument,
    class: &TreeClass,
    level: u32,
    (config, config_mods): (&Config, &ConfigMods),
    constants: &Poe1Constants,
    enemy_db: &mut ModDB<'_>,
) -> ModDB<'static> {
    let mut cached = ModDB::new();
    cached
        .state
        .conditions
        .clone_from(&enemy_db.state.conditions);
    register_high_precision_mods(&constants.high_precision_mods, &mut cached.state);
    constants::seed(
        &mut cached,
        [class.base_str, class.base_dex, class.base_int],
        level,
        config,
    );
    let bandit = config
        .text("bandit")
        .or(doc.meta.bandit.as_deref())
        .unwrap_or("None");
    constants::add_bandit(&mut cached, bandit);
    constants::add_pantheons(
        &mut cached,
        config,
        doc.meta.pantheon_major_god.as_deref(),
        doc.meta.pantheon_minor_god.as_deref(),
    );
    condition_effects::add_player_effects(&mut cached);
    add_custom_mods(&mut cached, config);
    apply_config(&mut cached, enemy_db, config);
    config_mods
        .player
        .iter()
        .for_each(|m| cached.add_mod(m.clone()));
    let on_enemy = |m: &&Mod| !config_effects::reads_player(m);
    config_effects::add_enemy_config(
        &mut cached,
        enemy_db,
        config_mods.enemy.iter().filter(on_enemy),
    );
    cached
}

/// Reads the enemy from the config and the selected boss skill, and adds its modifiers.
fn set_up_enemy(
    (db, enemy_db): (&mut ModDB<'_>, &mut ModDB<'_>),
    config: &mut Config,
    data: &GameDataBundle,
    (enemy_level, constants): (u32, &Poe1Constants),
) -> Enemy {
    add_pinnacle_boss(db, config);
    boss_skill::apply((db, enemy_db), config, data, (enemy_level, constants));
    let enemy = Enemy::from_config(config, enemy_level, constants);
    for m in enemy.mods() {
        enemy_db.add_mod(m);
    }
    enemy
}

/// The numbers that apply while the enemy options are empty, by input name.
pub(super) fn enemy_defaults(env: &Env<'_>) -> BTreeMap<String, f64> {
    let mut config = env.config.clone();
    for name in env.enemy.option_numbers(env.enemy_level).keys() {
        config.clear_number(name);
    }
    let level = enemy::level(&config, env.doc.meta.level.clamp(1, 100), env.constants);
    let enemy_level = (env.enemy_level, env.constants);
    boss_skill::set_defaults(&mut config, env.data, enemy_level);
    Enemy::from_config(&config, env.enemy_level, env.constants).option_numbers(level)
}

/// Adds the modifiers of the items. Returns the items and the skills that they and the passives
/// grant.
fn add_equipment(
    db: &mut ModDB<'_>,
    data: &GameDataBundle,
    mut item_entries: Vec<(SlotItem, ParsedItem, Vec<Mod>)>,
    keystones: &[String],
) -> (Vec<SlotItem>, Vec<GrantedSkill>) {
    setup_items::record_item_metadata(db, &item_entries);
    let granted_skills = granted_skills::collect(db, data, &item_entries);
    setup_items::give_shield_to_minions(keystones, &mut item_entries);
    setup_items::mirror_kalandras_touch(&mut item_entries);
    let mut items = Vec::with_capacity(item_entries.len());
    for (slot_item, _, mods) in item_entries {
        for m in mods {
            db.add_mod(m);
        }
        items.push(slot_item);
    }
    weapon_conditions::apply(db, &items);
    (items, granted_skills)
}

/// Player modifiers that start with those of `cached`, and take their state.
fn player_db<'a>(cached: &mut ModDB<'a>) -> ModDB<'a> {
    let mut db = ModDB::new();
    db.state = std::mem::take(&mut cached.state);
    db.add_db(cached);
    db
}

/// Adds the masteries, and the multipliers and conditions of the allocated passives.
fn add_tree_effects(db: &mut ModDB<'_>, tree: &PassiveTreeData, spec: &TreeSpec) {
    add_masteries(db, tree, spec);
    add_tree_multipliers(db, tree, spec);
    add_class_start_conditions(db, tree, spec);
}

/// Builds the player environment from the active tree spec, item set, and config set. `own_doc`
/// keeps the build with the socket groups of granted skills, when it is not `doc`.
pub(super) fn build_env<'a>(
    doc: &'a BuildDocument,
    own_doc: &'a OnceCell<BuildDocument>,
    &Poe1GameData {
        tree,
        data,
        constants,
    }: &Poe1GameData<'a>,
    mode: CalcMode,
) -> Result<Env<'a>, CalcError> {
    if doc.game != Game::Poe1 {
        return Err(CalcError::WrongGame);
    }
    let spec = active_spec(doc).ok_or(CalcError::NoTreeSpec)?;
    let class = find_class(tree, spec, doc)?;
    let level = doc.meta.level.clamp(1, 100);
    let resolved = config_effects::resolve(doc, data);
    let mut config = Config::new(resolved.set.as_ref());
    let mut enemy_db = ModDB::new();
    mode.set_conditions(&mut enemy_db.state);
    condition_effects::add_enemy_effects(&mut enemy_db);
    let mut cached_db = build_cached_player_db(
        doc,
        class,
        level,
        (&config, &resolved.mods),
        constants,
        &mut enemy_db,
    );
    let mut db = player_db(&mut cached_db);
    let options = gear::item_bases(data);
    let (mut item_entries, disabled) = usable_items(doc, spec, tree, data, &options, &config);
    let node_index = OnceCell::new();
    let granted = cluster::granted_nodes(
        &node_index,
        tree,
        &class.name,
        item_entries.iter().map(|(_, parsed, _)| parsed),
    );
    let jewels = gear::jewels_from_entries(&item_entries);
    let geometry = OnceCell::new();
    let radius = RadiusJewels::collect(&jewels, spec, tree, &geometry, &granted);
    let conquests = Conquests::collect(
        &jewels,
        tree,
        data,
        spec,
        cluster::class_start_id(tree, class),
        &geometry,
    )?;
    add_nodes(&mut db, tree, spec, radius, &conquests, data);
    add_tree_effects(&mut db, tree, spec);
    scale_bonuses(&db, &mut item_entries);
    setup_items::apply_split_personality(&db, tree, spec, class, &mut item_entries);
    cluster::apply(&mut db, &node_index, tree, spec, &item_entries, &granted);
    setup_items::record_gem_game_ids(&mut db, data);
    let allocated = keystones::allocated(tree, data, spec, &conquests);
    let (items, granted_skills) = add_equipment(&mut db, data, item_entries, &allocated);
    sockets::apply(&mut db, doc, data, &config, &items);
    let keystones = keystones::add(&mut db, tree, data, allocated);
    config_effects::add_conditional_enemy_config(&mut db, &mut enemy_db, &resolved.mods);
    let enemy_level = enemy::level(&config, level, constants);
    add_infinite_warcry_power(&mut db);
    condition_effects::add_alchemists_genius(&mut db);
    let flask_recoveries = flasks::apply(&mut db, doc, data, &options, &disabled, mode);
    let keystones = keystones::merge(&mut db, tree, data, keystones);
    let enemy = set_up_enemy(
        (&mut db, &mut enemy_db),
        &mut config,
        data,
        (enemy_level, constants),
    );
    let doc = granted_skills::doc_with_groups(doc, (&granted_skills, &db), own_doc);
    Ok(Env {
        db,
        cached_db,
        enemy_db,
        config,
        enemy_level,
        enemy,
        class_id: class.id,
        class_attributes: [class.base_str, class.base_dex, class.base_int].map(f64::from),
        gear: items,
        mode,
        doc,
        data,
        parse_options: options,
        constants,
        skill_ailments: SkillAilments::default(),
        applied_enemy_modifiers: Vec::new(),
        flask_recoveries,
        minion_buffs: Vec::new(),
        spectre_mods: Vec::new(),
        guardian: None,
        skill_reservations: BTreeMap::new(),
        granted_skills,
        keystones,
        is_minion: false,
    })
}
