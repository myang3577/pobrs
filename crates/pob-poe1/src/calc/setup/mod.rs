//! Calculation environment (`calcs.initEnv` in `Modules/CalcSetup.lua`).

pub(super) mod boss_skill;
mod config_mods;
#[cfg(test)]
mod config_mods_tests;
mod enemy_config;
mod full_dps_store;
mod items;
mod passive_tree;
pub(super) mod slot_mods;
#[cfg(test)]
pub(super) mod test_env;
mod weapon_conditions;

pub(super) use items::socket_color_mods;

use std::collections::HashSet;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, NodeOverride, TreeSpec};
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModTag, ModType, StoreState};
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeClass, TreeNode};

use super::buffs::enemy_ailments::SkillAilments;
use super::buffs::flasks;
use super::buffs::gems::minion_buffs::MinionBuff;
use super::cluster;
use super::config::Config;
use super::constants;
use super::enemy;
use super::error::CalcError;
use super::gear::{self, SlotItem};
use crate::item::ParseOptions;
use crate::item::ParsedItem;
use crate::mod_parser::{parse_keystone, parse_line, parse_stats_strings};
use items as setup_items;
use passive_tree::{Conquests, RadiusJewels};
pub use passive_tree::{
    TimelessConqueror, TimelessJewelKind, TimelessModRef, TimelessNodeChange, TimelessScanError,
    TimelessSeedNode, TimelessSeedScan, TreeGeometry, passive_tree_annotations,
    timeless_jewel_kind, timeless_jewel_kinds, timeless_radius_nodes, timeless_radius_nodes_with,
};

pub(super) use full_dps_store::FullDpsPlayerStore;

/// Everything the calculation stages read.
pub(super) struct Env<'a> {
    pub(super) db: ModDB<'a>,
    /// Setup-cached player modifiers (`CalcSetup.lua:602-699`), kept with empty state so the Full
    /// DPS pass can layer runtime modifiers on top of it as a separate `MORE` rounding boundary.
    pub(super) cached_db: ModDB<'static>,
    pub(super) enemy_db: ModDB<'static>,
    pub(super) config: Config,
    pub(super) enemy_level: u32,
    pub(super) enemy: enemy::Enemy,
    pub(super) class_id: u32,
    pub(super) gear: Vec<SlotItem>,
    pub(super) doc: &'a BuildDocument,
    pub(super) data: &'a GameDataBundle,
    pub(super) constants: Option<&'a GameConstantsBundle>,
    /// Facts about the active skills that the enemy ailments read.
    pub(super) skill_ailments: SkillAilments,
    /// Active life and mana flasks applied after buffs and auras (`CalcPerform.lua:3219`).
    pub(super) flask_recoveries: flasks::PendingFlaskRecoveries,
    /// Buffs and auras of the player's skills that affect minions (`minionBuffs`).
    pub(super) minion_buffs: Vec<MinionBuff>,
}

impl Env<'_> {
    /// Returns the item in a slot.
    pub(super) fn item(&self, slot: &str) -> Option<&SlotItem> {
        self.gear.iter().find(|item| item.slot == slot)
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
    if node.kind == NodeKind::Keystone
        && let Some(result) = parse_keystone(&node.name)
    {
        return result.with_source(&source).mods;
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

fn apply_config_buff_flags(db: &mut ModDB<'_>, config: &Config) {
    for (flag_name, cond_name) in [
        ("buffOnslaught", "Onslaught"),
        ("buffArcaneSurge", "AffectedByArcaneSurge"),
        ("buffFortification", "Fortified"),
        ("buffTailwind", "Tailwind"),
        ("buffPhasing", "Phasing"),
        ("buffAdrenaline", "Adrenaline"),
        ("buffUnholyMight", "UnholyMight"),
        ("buffChaoticMight", "ChaoticMight"),
        ("buffAccelerationShrine", "AccelerationShrine"),
        ("buffBrutalShrine", "BrutalShrine"),
        ("buffDiamondShrine", "DiamondShrine"),
        ("buffDivineShrine", "DivineShrine"),
        ("buffEchoingShrine", "EchoingShrine"),
        ("buffGloomShrine", "GloomShrine"),
        ("buffGreaterFreezingShrine", "GreaterFreezingShrine"),
        ("buffGreaterShockingShrine", "GreaterShockingShrine"),
        ("buffGreaterSkeletalShrine", "GreaterSkeletalShrine"),
        ("buffImpenetrableShrine", "ImpenetrableShrine"),
        ("buffMassiveShrine", "MassiveShrine"),
        ("buffReplenishingShrine", "ReplenishingShrine"),
        ("buffResistanceShrine", "ResistanceShrine"),
        ("buffResonatingShrine", "ResonatingShrine"),
        ("buffLesserAccelerationShrine", "LesserAccelerationShrine"),
        ("buffLesserBrutalShrine", "LesserBrutalShrine"),
        ("buffLesserImpenetrableShrine", "LesserImpenetrableShrine"),
        ("buffLesserMassiveShrine", "LesserMassiveShrine"),
        ("buffLesserReplenishingShrine", "LesserReplenishingShrine"),
        ("buffLesserResistanceShrine", "LesserResistanceShrine"),
        ("buffBloodShrineOfRats", "BloodShrineOfRats"),
        ("buffBloodShrineOfLocusts", "BloodShrineOfLocusts"),
        ("buffBloodShrineOfToads", "BloodShrineOfToads"),
        ("buffBloodShrineOfCrows", "BloodShrineOfCrows"),
        ("buffBloodShrineOfBats", "BloodShrineOfBats"),
    ] {
        if config.flag(flag_name) {
            db.state.set_condition(cond_name, true);
        }
    }
    if config.flag("buffElusive") {
        for name in ["Condition:Elusive", "Elusive"] {
            db.add_mod(
                Mod::flag(name)
                    .with_source("Config")
                    .with_tag(ModTag::condition("Combat"))
                    .with_tag(ModTag::condition("CanBeElusive")),
            );
        }
        if let Some(effect) = config.input_number("overrideBuffElusive") {
            db.add_mod(
                Mod::number("ElusiveEffect", ModType::Override, effect).with_source("Config"),
            );
        }
    }
    if let Some(fort) = config.input_number("overrideFortification")
        && fort > 0.0
    {
        db.add_mod(
            Mod::number("FortificationStacks", ModType::Override, fort).with_source("Config"),
        );
    }
}

/// Adds the modifiers of keystones that config checks grant (`mergeKeystones`). A keystone that
/// the tree already allocates is applied once (`env.keystonesAdded`).
fn add_granted_keystones(
    db: &mut ModDB<'_>,
    config: &Config,
    tree: &PassiveTreeData,
    spec: &TreeSpec,
    conquests: &Conquests,
    data: &GameDataBundle,
) {
    let allocated = |keystone: &str| {
        spec.nodes
            .iter()
            .filter_map(|id| tree.node(*id))
            .any(|node| {
                node.kind == NodeKind::Keystone && conquests.effective_name(data, node) == keystone
            })
    };
    for keystone in config.granted_keystones().filter(|name| !allocated(name)) {
        let mods = parse_keystone(keystone).map(|result| result.with_source("Config").mods);
        mods.unwrap_or_default()
            .into_iter()
            .for_each(|m| db.add_mod(m));
    }
}

fn apply_config(db: &mut ModDB<'_>, enemy_db: &mut ModDB<'_>, config: &Config) {
    for (name, value) in config.conditions() {
        if !value || name == "Stationary" {
            continue;
        }
        db.add_mod(Mod::flag(&format!("Condition:{name}")).with_source("Config"));
        if let Some(enemy_cond) = name.strip_prefix("Enemy") {
            enemy_db.add_mod(Mod::flag(&format!("Condition:{enemy_cond}")).with_source("Config"));
        }
    }
    if config.stationary_seconds() > 0.0 {
        db.add_mod(Mod::flag("Condition:Stationary").with_source("Config"));
    }
    // `conditionCritRecently` also sets `SkillCritRecently` (`ConfigOptions.lua:1274-1277`).
    if config.flag("conditionCritRecently") {
        db.add_mod(Mod::flag("Condition:SkillCritRecently").with_source("Config"));
    }
    // Boss configurations count as unique enemies (`ConfigOptions.lua:2151,2185,2218`).
    if matches!(
        config.text("enemyIsBoss").unwrap_or("Pinnacle"),
        "Boss" | "Pinnacle" | "Uber"
    ) {
        enemy_db.state.set_condition("RareOrUnique", true);
    }
    // A rare or unique target satisfies `while a Rare or Unique Enemy is Nearby` as well.
    if enemy_db.get_condition("RareOrUnique", &EvalConfig::default()) {
        enemy_db
            .state
            .set_condition("NearbyRareOrUniqueEnemy", true);
    }
    // Calculations run in combat mode (`CalcSetup.lua:133`).
    db.state.set_condition("Combat", true);
    enemy_db.state.set_condition("Combat", true);
    // The default buff mode is effective DPS (`CalcSetup.lua:131`).
    db.state.set_condition("Effective", true);
    enemy_db.state.set_condition("Effective", true);
    apply_config_buff_flags(db, config);
    config_mods::apply_multipliers(db, enemy_db, config);
    enemy_config::add_covered_in_effects(db, config);
    enemy_config::add_enemy_multipliers(enemy_db, config);
    config_mods::apply(db, enemy_db, config);
    match config.text("repeatMode").unwrap_or("AVERAGE") {
        "FINAL" | "FINAL_DPS" => db.state.set_condition("alwaysFinalRepeat", true),
        "NONE" => {}
        _ => db.state.set_condition("averageRepeat", true),
    }
}

/// Pinnacle bosses give a high warcry power.
fn add_pinnacle_boss(db: &mut ModDB<'_>, constants: Option<&GameConstantsBundle>, config: &Config) {
    if constants
        .and_then(|c| c.misc_const("pinnacleBossDPSMult"))
        .is_some()
        && config.text("enemyIsBoss").unwrap_or("Pinnacle") != "None"
    {
        db.add_mod(Mod::number("WarcryPower", ModType::Base, 20.0).with_source("Boss"));
        db.state.set_multiplier("EnemyPower", 20.0);
    }
}

/// Increased effect of corrupted magic jewels (`Adorned`) from all equipped items.
fn adorned_jewel_effect(item_entries: &[(SlotItem, ParsedItem, Vec<Mod>)]) -> f64 {
    item_entries
        .iter()
        .flat_map(|(_, _, mods)| mods)
        .filter(|m| m.name == "CorruptedMagicJewelEffect" && m.mod_type == ModType::Inc)
        .filter_map(|m| m.value.as_number())
        .sum()
}

/// Builds the setup-cached player modifier prefix (`CalcSetup.lua:602-699`): base constants,
/// bandit, pantheons, custom modifiers, and config inputs.
fn build_cached_player_db(
    doc: &BuildDocument,
    class: &TreeClass,
    level: u32,
    config: &Config,
    constants: Option<&GameConstantsBundle>,
    enemy_db: &mut ModDB<'_>,
) -> ModDB<'static> {
    let mut cached = ModDB::new();
    // Keep 4-digit flooring for `SupportManaMultiplier` even when constants are omitted in tests.
    cached
        .state
        .set_high_precision_mod("SupportManaMultiplier", ModType::More, 4);
    if let Some(bundle) = constants {
        // Unknown mod types in the bundle only lose precision, so a failure is not fatal.
        let _ = bundle.register_high_precision_mods(&mut cached.state);
    }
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
    add_custom_mods(&mut cached, config);
    apply_config(&mut cached, enemy_db, config);
    cached
}

/// Equipped items that the build can use: `Ring 3` only when the tree grants it, and abyssal
/// jewels only in existing sockets.
fn usable_items(
    doc: &BuildDocument,
    spec: &TreeSpec,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    options: &ParseOptions,
    ignore_jewel_limits: bool,
) -> Vec<(SlotItem, ParsedItem, Vec<Mod>)> {
    let allow_ring3 = tree_allows_third_ring(tree, spec);
    let entries = gear::equipped_parsed(doc, spec, options, ignore_jewel_limits)
        .into_iter()
        .filter(|(slot, _, _)| allow_ring3 || slot != "Ring 3")
        .map(|(slot, raw_id, parsed)| gear::process_parsed(&slot, raw_id, parsed, data))
        .collect();
    gear::filter_abyssal(entries)
}

/// Builds the player environment from the active tree spec, item set, and config set.
pub(super) fn build_env<'a>(
    doc: &'a BuildDocument,
    tree: &PassiveTreeData,
    data: &'a GameDataBundle,
    constants: Option<&'a GameConstantsBundle>,
) -> Result<Env<'a>, CalcError> {
    if doc.game != Game::Poe1 {
        return Err(CalcError::WrongGame);
    }
    let spec = active_spec(doc).ok_or(CalcError::NoTreeSpec)?;
    let class = find_class(tree, spec, doc)?;
    let level = doc.meta.level.clamp(1, 100);
    let config = Config::from_document(doc);
    let mut enemy_db = ModDB::new();
    enemy_config::add_condition_effects(&mut enemy_db);
    let mut cached_db =
        build_cached_player_db(doc, class, level, &config, constants, &mut enemy_db);
    let mut db = ModDB::new();
    db.state = std::mem::take(&mut cached_db.state);
    db.add_db(&cached_db);
    let options = ParseOptions {
        bases: gear::item_bases(data),
        ..ParseOptions::default()
    };
    let ignore_jewel_limits = config.flag("ignoreJewelLimits");
    let mut item_entries = usable_items(doc, spec, tree, data, &options, ignore_jewel_limits);
    let granted = cluster::granted_nodes(
        tree,
        &class.name,
        item_entries.iter().map(|(_, parsed, _)| parsed),
    );
    let jewels = gear::jewels_from_entries(&item_entries);
    let radius = RadiusJewels::collect(&jewels, spec, tree, &granted);
    let conquests = Conquests::collect(
        &jewels,
        tree,
        data,
        spec,
        cluster::class_start_id(tree, class),
    );
    add_nodes(&mut db, tree, spec, radius, &conquests, data);
    add_granted_keystones(&mut db, &config, tree, spec, &conquests, data);
    add_masteries(&mut db, tree, spec);
    add_tree_multipliers(&mut db, tree, spec);
    let adorned_inc = adorned_jewel_effect(&item_entries);
    gear::apply_jewel_scaling(&db, &mut item_entries, adorned_inc);
    setup_items::apply_split_personality(&db, tree, spec, class, &mut item_entries);
    setup_items::mirror_kalandras_touch(&mut item_entries);
    cluster::apply(&mut db, tree, spec, &item_entries, &granted);
    setup_items::record_item_metadata(&mut db, &item_entries);
    setup_items::record_gem_game_ids(&mut db, data);
    setup_items::record_socketed_gems(&mut db, doc, data, &item_entries);
    let mut items = Vec::with_capacity(item_entries.len());
    for (slot_item, _, mods) in item_entries {
        for m in mods {
            db.add_mod(m);
        }
        items.push(slot_item);
    }
    weapon_conditions::apply(&mut db, &items);
    let enemy_level = enemy::level(&config, level, constants);
    add_pinnacle_boss(&mut db, constants, &config);
    config_mods::add_infinite_warcry_power(&mut db);
    let flask_recoveries = flasks::apply(&mut db, doc, data, &options);
    let enemy = boss_skill::setup(&mut db, &mut enemy_db, &config, enemy_level, constants);
    Ok(Env {
        db,
        cached_db,
        enemy_db,
        config,
        enemy_level,
        enemy,
        class_id: class.id,
        gear: items,
        doc,
        data,
        constants,
        skill_ailments: SkillAilments::default(),
        flask_recoveries,
        minion_buffs: Vec::new(),
    })
}
