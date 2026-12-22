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
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use pob_core::build_xml::{BuildDocument, PartyExports, PartyMember, TreeSpec};
use pob_core::calc_mode::ActorEffects;
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};
use pob_core::{CalcMode, CalcWarnings, Game};
use pob_data_gen::constants::{Poe1Constants, register_high_precision_mods};
use pob_data_gen::game_data::{ConfigMods, GameDataBundle};
use pob_data_gen::tree::{PassiveTreeData, TreeClass, TreeNode};

use super::Poe1GameData;
use super::buffs::enemy::ailments::SkillAilments;
use super::buffs::flasks;
use super::buffs::gems::guardian::GuardianEffects;
use super::buffs::gems::minion_buffs::MinionBuff;
use super::buffs::gems::use_second_weapon_set;
use super::buffs::party;
use super::cluster;
use super::cluster::ClusterJewels;
use super::config::Config;
use super::constants;
use super::enemy::{self, Enemy};
use super::error::CalcError;
use super::gear::weapon::WeaponData;
use super::gear::{self, ReplacedJewel, SlotItem};
use crate::item::ItemBases;
use crate::item::ParsedItem;
use crate::mod_parser::ModParser;
use granted_skills::GrantedSkill;
use granted_skills::explode_sources::explode_sources;
use items as setup_items;
use items::{ItemEntry, usable_items};
pub(super) use passive_tree::is_jewel_line;
use passive_tree::{Conquests, RadiusJewels, add_tree_effects, final_node_mods, node_mods};
pub use passive_tree::{
    TimelessConqueror, TimelessJewelKind, TimelessModRef, TimelessNodeChange, TimelessScanError,
    TimelessSeedNode, TimelessSeedScan, TimelessSmallPassives, TreeGeometry, active_ascendancy,
    jewel_radii, node_granted_skills, passive_tree_annotations, rolled_legion_lines,
    timeless_jewel_kind, timeless_jewel_kinds, timeless_radius_nodes, timeless_radius_nodes_with,
    unconnected_nodes, unsupported_stat_lines,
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
    /// Stats of imported party members.
    pub(super) party_member: PartyMember,
    pub(super) data: &'a GameDataBundle,
    /// Item parser input.
    pub(super) parse_options: Arc<ItemBases>,
    pub(super) constants: &'a Poe1Constants,
    pub(super) parser: &'a ModParser,
    /// Facts about the active skills that the enemy ailments read.
    pub(super) skill_ailments: SkillAilments,
    /// `EnemyModifier` modifiers of the player that the enemy has (`appliedEnemyModifiers`).
    pub(super) applied_enemy_modifiers: Vec<Mod>,
    /// Active life and mana flasks applied after buffs and auras (`CalcPerform.lua:3219`).
    pub(super) flask_recoveries: flasks::PendingFlaskRecoveries,
    /// Buffs and auras of the player's skills that affect minions (`minionBuffs`).
    pub(super) minion_buffs: Vec<MinionBuff>,
    /// The buffs that the build exports for its party members, from the buff pass.
    pub(super) party_exports: Option<PartyExports>,
    /// The upstream source of each allocated passive, `Tree:<id>`, by the source of `pobrs`, for
    /// an export of the buffs.
    pub(super) tree_sources: BTreeMap<String, String>,
    /// `extraAura` modifiers of the party members, which the minions also get.
    pub(super) party_extra_auras: Vec<Mod>,
    /// Modifiers that the specters of the player give to its minions.
    pub(super) specter_mods: Vec<Mod>,
    /// Effects of the items of the Animated Guardian.
    pub(super) guardian: Option<GuardianEffects>,
    /// Mana and life that each skill reserves, by skill name.
    pub(super) skill_reservations: BTreeMap<String, super::buffs::reservation::SkillReservation>,
    /// Skills that items and passives grant.
    pub(super) granted_skills: Vec<GrantedSkill>,
    /// Sources of the explosions of enemies, one for each gem of the explosion group.
    pub(super) explode_sources: Vec<String>,
    /// Names of the keystones that the player has (`keystonesAdded`).
    pub(super) keystones: Vec<String>,
    /// Whether the actor is a minion of the player.
    pub(super) is_minion: bool,
    /// Problems that the calculation finds.
    pub(super) calc_warnings: CalcWarnings,
    /// Names of the buffs, debuffs, and curses that apply.
    pub(super) effects: ActorEffects,
    /// For a minion, the multipliers of the items of the player (`env.itemModDB.multipliers`).
    /// The player has them in its own store.
    pub(super) player_item_multipliers: HashMap<String, f64>,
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

fn add_lines(db: &mut ModDB<'_>, stats: &[String], source: &str, parser: &ModParser) {
    for m in parser.parse_stats_strings(stats, source) {
        db.add_mod(m);
    }
}

/// True when an allocated node grants the `Ring 3` slot (`CalcSetup.lua:825`).
fn tree_allows_third_ring(tree: &PassiveTreeData, spec: &TreeSpec, parser: &ModParser) -> bool {
    spec.nodes
        .iter()
        .filter_map(|id| tree.node(*id))
        .any(|node| {
            let replaced = spec.overrides.iter().find(|over| over.node_id == node.id);
            node_mods(node, replaced, parser)
                .iter()
                .any(|m| m.name == "AdditionalRingSlot")
        })
}

/// Adds the modifiers of the allocated nodes, changed by the jewels with a radius.
fn add_nodes(
    db: &mut ModDB<'_>,
    (tree, spec): (&PassiveTreeData, &TreeSpec),
    mut radius: RadiusJewels,
    conquests: &Conquests,
    (data, parser): (&GameDataBundle, &ModParser),
) {
    let nodes = final_node_mods(
        (tree, spec),
        &mut radius,
        (conquests, data, parser),
        &db.state,
    );
    for (_, _, mods) in nodes.into_iter().filter(|(_, allocated, _)| *allocated) {
        for m in mods {
            db.add_mod(m);
        }
    }
    for m in radius.finish() {
        db.add_mod(m);
    }
}

/// Adds the custom modifiers of the config set (`ConfigTab:BuildModList`). Lines that the parser
/// cannot fully read are ignored.
fn add_custom_mods(db: &mut ModDB<'_>, config: &Config, parser: &ModParser) {
    for (source, line) in config.custom_mods() {
        let result = parser.parse_line(&line).with_source(source);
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
    (constants, parser): (&Poe1Constants, &ModParser),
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
        constants,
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
        parser,
    );
    condition_effects::add_player_effects(&mut cached);
    add_custom_mods(&mut cached, config, parser);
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
    // `CalcSetup.lua:697` adds the modifiers of the Party tab after those of the config. Those
    // that read the player wait for its buffs (`party::add_enemy_mods_of_player`).
    let party = party::enemy_mods(&doc.party);
    config_effects::add_enemy_config(&mut cached, enemy_db, party.iter().filter(on_enemy));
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
    // The accuracy of a monster of the level of the enemy (`CalcSetup.lua:689`).
    let accuracy = constants.monster_tables.accuracy.at_level(enemy_level);
    enemy_db.add_mod(Mod::number("Accuracy", ModType::Base, accuracy).with_source("Base"));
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

/// Adds the modifiers of the items. Returns the items and the skills that they, the `unworn`
/// items, the items of the other weapon set, and the passives grant.
fn add_equipment(
    db: &mut ModDB<'_>,
    (doc, data, parser): (&BuildDocument, &GameDataBundle, &ModParser),
    (mut item_entries, unworn): (Vec<ItemEntry>, &[ItemEntry]),
    keystones: &[String],
) -> (Vec<SlotItem>, Vec<GrantedSkill>) {
    setup_items::record_item_metadata(db, &item_entries);
    let options = gear::item_bases(data);
    let other_set: Vec<_> = gear::other_weapon_set(doc, &options, parser)
        .into_iter()
        .map(|(slot, raw_id, parsed)| gear::process_parsed(&slot, raw_id, parsed, data, parser))
        .collect();
    let items = (&item_entries[..], unworn, &other_set[..]);
    let granted_skills = granted_skills::collect(db, data, items, use_second_weapon_set(doc));
    setup_items::give_shield_to_minions(keystones, &mut item_entries);
    setup_items::mirror_kalandras_touch(&mut item_entries, data, parser);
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

/// Enemy modifiers of the calculation mode and the conditions, before the config.
fn new_enemy_db(mode: CalcMode) -> ModDB<'static> {
    let mut enemy_db = ModDB::new();
    mode.set_conditions(&mut enemy_db.state);
    condition_effects::add_enemy_effects(&mut enemy_db);
    enemy_db
}

/// Player modifiers that start with those of `cached`, and take their state.
fn player_db<'a>(cached: &mut ModDB<'a>) -> ModDB<'a> {
    let mut db = ModDB::new();
    db.state = std::mem::take(&mut cached.state);
    db.add_db(cached);
    db
}

/// Adds the allocated passives with the effects of the jewels: the radius jewels and the
/// timeless jewels. Returns the passives that the timeless jewels conquer.
fn add_tree_with_jewels(
    db: &mut ModDB<'_>,
    (tree, spec, class): (&PassiveTreeData, &TreeSpec, &TreeClass),
    (data, parser): (&GameDataBundle, &ModParser),
    (item_entries, original): (&[ItemEntry], Option<(u32, Option<&ParsedItem>)>),
    granted: &[&TreeNode],
) -> Result<(Conquests, ClusterJewels), CalcError> {
    let jewels = gear::jewels_from_entries(item_entries);
    // A replaced jewel changes the items only. The tree keeps the jewels of the spec.
    let spec_jewels = original.map_or_else(
        || jewels.clone(),
        |(socket, item)| gear::spec_jewels(&jewels, socket, item),
    );
    let geometry = OnceCell::new();
    let radius = RadiusJewels::collect(&jewels, spec, (data, tree), &geometry, granted, parser);
    let conquests = Conquests::collect(
        &spec_jewels,
        tree,
        (data, parser),
        spec,
        cluster::class_start_id(tree, class),
        &geometry,
    )?;
    add_nodes(db, (tree, spec), radius, &conquests, (data, parser));
    Ok((conquests, ClusterJewels::new(&spec_jewels, parser)))
}

/// Adds the allocated passives with the effects of the jewels and the cluster subgraphs, and
/// scales the jewels whose effect grows with the distance to the class start. `replaced` changes
/// the items only. Returns the passives that the timeless jewels conquer.
fn add_passive_tree(
    db: &mut ModDB<'static>,
    (tree, spec, class): (&PassiveTreeData, &TreeSpec, &TreeClass),
    (doc, data, options, parser): (&BuildDocument, &GameDataBundle, &ItemBases, &ModParser),
    item_entries: &mut [ItemEntry],
    (replaced, exclude_granted_node): (Option<ReplacedJewel<'_>>, Option<u32>),
) -> Result<Conquests, CalcError> {
    let node_index = OnceCell::new();
    let mut granted = cluster::granted_nodes(
        &node_index,
        tree,
        &class.name,
        item_entries.iter().map(|(_, parsed, _)| parsed),
        parser,
    );
    if let Some(excluded) = exclude_granted_node {
        granted.retain(|node| node.id != excluded);
    }
    let original = replaced.map(|jewel| {
        (
            jewel.socket,
            gear::spec_jewel(doc, spec, jewel, options, parser),
        )
    });
    let original = original
        .as_ref()
        .map(|(socket, item)| (*socket, item.as_ref()));
    let (conquests, clusters) = add_tree_with_jewels(
        db,
        (tree, spec, class),
        (data, parser),
        (item_entries, original),
        &granted,
    )?;
    add_tree_effects(db, tree, spec, (data, &conquests, parser));
    scale_bonuses(db, item_entries);
    let links = cluster::subgraph_links(&clusters);
    setup_items::apply_split_personality(db, (tree, spec, class), &links, item_entries);
    cluster::apply(db, &node_index, (tree, spec), &clusters, &granted, parser);
    Ok(conquests)
}

/// Builds the player environment from the active tree spec, item set, and config set. `own_doc`
/// keeps the build with the socket groups of granted skills, when it is not `doc`. `replaced`
/// takes the place of the jewel of its socket.
pub(super) fn build_env<'a>(
    doc: &'a BuildDocument,
    own_doc: &'a OnceCell<BuildDocument>,
    &Poe1GameData {
        tree,
        data,
        constants,
        parser,
    }: &Poe1GameData<'a>,
    (mode, replaced, exclude_granted_node): (CalcMode, Option<ReplacedJewel<'_>>, Option<u32>),
) -> Result<Env<'a>, CalcError> {
    if doc.game != Game::Poe1 {
        return Err(CalcError::WrongGame);
    }
    let spec = active_spec(doc).ok_or(CalcError::NoTreeSpec)?;
    let class = find_class(tree, spec, doc)?;
    let level = doc.meta.level.clamp(1, 100);
    let resolved = config_effects::resolve(doc, data);
    let mut config = Config::new(resolved.set.as_ref());
    let mut enemy_db = new_enemy_db(mode);
    let mut cached_db = build_cached_player_db(
        doc,
        class,
        level,
        (&config, &resolved.mods),
        (constants, parser),
        &mut enemy_db,
    );
    let mut db = player_db(&mut cached_db);
    let options = gear::item_bases(data);
    let usable = usable_items(doc, spec, tree, data, (&options, &config, parser), replaced);
    let mut calc_warnings = usable.warnings(&options, tree, spec);
    let (mut item_entries, disabled, unworn) = (usable.entries, usable.disabled, usable.unworn);
    let conquests = add_passive_tree(
        &mut db,
        (tree, spec, class),
        (doc, data, &options, parser),
        &mut item_entries,
        (replaced, exclude_granted_node),
    )?;
    setup_items::record_gem_game_ids(&mut db, data);
    let allocated = keystones::allocated(tree, data, spec, &conquests);
    let (items, granted_skills) = add_equipment(
        &mut db,
        (doc, data, parser),
        (item_entries, &unworn),
        &allocated,
    );
    calc_warnings.socket_limit = sockets::apply(&mut db, doc, data, &config, &items);
    let keystones = keystones::add(&mut db, tree, data, allocated, parser);
    config_effects::add_conditional_enemy_config(&mut db, &mut enemy_db, &resolved.mods.enemy);
    let enemy_level = enemy::level(&config, level, constants);
    add_infinite_warcry_power(&mut db);
    condition_effects::add_alchemists_genius(&mut db);
    let flask_recoveries = flasks::apply(&mut db, doc, (data, &options, parser), &disabled, mode);
    let keystones = keystones::merge(&mut db, tree, data, keystones, parser);
    let enemy = set_up_enemy(
        (&mut db, &mut enemy_db),
        &mut config,
        data,
        (enemy_level, constants),
    );
    let explode_sources = explode_sources(&db, (doc, spec, tree), (data, &options, parser));
    let doc = granted_skills::doc_with_groups(doc, (&granted_skills, &explode_sources), own_doc);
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
        party_member: doc.party.member(),
        data,
        parse_options: options,
        constants,
        parser,
        skill_ailments: SkillAilments::default(),
        applied_enemy_modifiers: Vec::new(),
        flask_recoveries,
        minion_buffs: Vec::new(),
        party_exports: None,
        tree_sources: party::export::tree_sources(doc, tree, spec),
        party_extra_auras: Vec::new(),
        specter_mods: Vec::new(),
        guardian: None,
        skill_reservations: BTreeMap::new(),
        granted_skills,
        explode_sources,
        keystones,
        is_minion: false,
        calc_warnings,
        effects: ActorEffects::default(),
        player_item_multipliers: HashMap::new(),
    })
}
