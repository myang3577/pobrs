//! Calculation environment (`calcs.initEnv` in `Modules/CalcSetup.lua`).

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, NodeOverride, TreeSpec};
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModFlags, ModStore, ModType};
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeClass, TreeNode};

use super::buffs::flasks;
use super::cluster;
use super::config::Config;
use super::constants;
use super::enemy;
use super::error::CalcError;
use super::gear::{self, SlotItem};
use super::weapon;
use crate::item::ParseOptions;
use crate::mod_parser::{ModParser, parse_keystone};

/// Everything the calculation stages read.
pub(super) struct Env<'a> {
    pub(super) db: ModDB<'static>,
    pub(super) enemy_db: ModDB<'static>,
    pub(super) config: Config,
    pub(super) enemy_level: u32,
    pub(super) enemy: enemy::Enemy,
    pub(super) class_id: u32,
    pub(super) gear: Vec<SlotItem>,
    pub(super) doc: &'a BuildDocument,
    pub(super) data: &'a GameDataBundle,
    pub(super) constants: Option<&'a GameConstantsBundle>,
}

impl Env<'_> {
    /// Returns the item in a slot.
    pub(super) fn item(&self, slot: &str) -> Option<&SlotItem> {
        self.gear.iter().find(|item| item.slot == slot)
    }
}

fn active_spec(doc: &BuildDocument) -> Option<&TreeSpec> {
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

fn add_lines(db: &mut ModDB<'_>, parser: &mut ModParser, lines: &str, source: &str) {
    for line in lines.lines().filter(|line| !line.trim().is_empty()) {
        for m in parser.parse(line).with_source(source).mods {
            db.add_mod(m);
        }
    }
}

fn add_node(
    db: &mut ModDB<'_>,
    parser: &mut ModParser,
    node: &TreeNode,
    replaced: Option<&NodeOverride>,
) {
    let source = format!("Tree:{}", node.name);
    if let Some(over) = replaced {
        // Tattoos replace the node text.
        for line in &over.lines {
            add_lines(db, parser, line, &source);
        }
        return;
    }
    if node.kind == NodeKind::Keystone
        && let Some(result) = parse_keystone(&node.name)
    {
        for m in result.with_source(&source).mods {
            db.add_mod(m);
        }
        return;
    }
    if matches!(node.kind, NodeKind::ClassStart | NodeKind::AscendancyStart) {
        return;
    }
    for stat in &node.stats {
        add_lines(db, parser, stat, &source);
    }
}

/// Adds the stats of the selected mastery effects of allocated mastery nodes.
fn add_masteries(
    db: &mut ModDB<'_>,
    parser: &mut ModParser,
    tree: &PassiveTreeData,
    spec: &TreeSpec,
) {
    for (node_id, effect_id) in &spec.mastery_effects {
        let Some(node) = spec
            .nodes
            .contains(node_id)
            .then(|| tree.node(*node_id))
            .flatten()
        else {
            continue;
        };
        let source = format!("Tree:{}", node.name);
        for stat in tree.mastery_effect_stats(*effect_id).unwrap_or_default() {
            add_lines(db, parser, stat, &source);
        }
    }
}

/// Adds the custom modifiers of the config set (`ConfigTab:BuildModList`). Lines that the parser
/// cannot fully read are ignored.
fn add_custom_mods(db: &mut ModDB<'_>, parser: &mut ModParser, config: &Config) {
    for line in config.custom_mods() {
        let result = parser.parse(&line).with_source("Custom");
        if result.is_complete() {
            for m in result.mods {
                db.add_mod(m);
            }
        }
    }
}

fn apply_config(db: &mut ModDB<'_>, enemy_db: &mut ModDB<'_>, config: &Config) {
    for (name, value) in config.conditions() {
        db.state.set_condition(name, value);
        if let Some(enemy_cond) = name.strip_prefix("Enemy") {
            enemy_db.state.set_condition(enemy_cond, value);
        }
    }
    if config.flag("buffOnslaught") {
        db.state.set_condition("Onslaught", true);
    }
    if config.flag("buffArcaneSurge") {
        db.state.set_condition("AffectedByArcaneSurge", true);
    }
    for (name, value) in config.multipliers() {
        db.state.set_multiplier(name, value);
    }
    for charge in ["Power", "Frenzy", "Endurance"] {
        let max = db.sum(
            ModType::Base,
            &[&format!("{charge}ChargesMax")],
            &EvalConfig::default(),
        );
        let count = config
            .number(&format!("override{charge}Charges"))
            .or_else(|| config.flag(&format!("use{charge}Charges")).then_some(max))
            .unwrap_or(0.0);
        db.state
            .set_multiplier(&format!("{charge}Charge"), count.min(max));
        db.state
            .set_condition(&format!("Have{charge}Charge"), count > 0.0);
    }
}

fn weapon_conditions(db: &mut ModDB<'_>, gear: &[SlotItem]) {
    let slot = |name: &str| gear.iter().find(|item| item.slot == name);
    let main = slot("Weapon 1").and_then(|item| item.weapon.as_ref());
    let off = slot("Weapon 2");
    let shield = off.is_some_and(|item| item.item_type == "Shield");
    db.state.set_condition("UsingShield", shield);
    db.state.set_condition("OffHandIsEmpty", off.is_none());
    db.state.set_condition("Unarmed", main.is_none());
    if let Some((flag, one_hand, melee)) = main.and_then(|w| weapon::type_info(&w.item_type)) {
        db.state
            .set_condition(&format!("Using{}", flag_name(flag)), true);
        db.state.set_condition("UsingMeleeWeapon", melee);
        db.state.set_condition(
            if one_hand {
                "UsingOneHandedWeapon"
            } else {
                "UsingTwoHandedWeapon"
            },
            true,
        );
        let dual = off.is_some_and(|item| item.weapon.is_some());
        db.state.set_condition("DualWielding", dual);
    }
}

fn flag_name(flag: ModFlags) -> &'static str {
    [
        (ModFlags::AXE, "Axe"),
        (ModFlags::BOW, "Bow"),
        (ModFlags::CLAW, "Claw"),
        (ModFlags::DAGGER, "Dagger"),
        (ModFlags::MACE, "Mace"),
        (ModFlags::STAFF, "Staff"),
        (ModFlags::SWORD, "Sword"),
        (ModFlags::WAND, "Wand"),
    ]
    .into_iter()
    .find_map(|(f, name)| (f == flag).then_some(name))
    .unwrap_or("Unarmed")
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
    let mut db = ModDB::new();
    let mut enemy_db = ModDB::new();
    if let Some(bundle) = constants {
        // Unknown mod types in the bundle only lose precision, so a failure is not fatal.
        let _ = bundle.register_high_precision_mods(&mut db.state);
    }
    constants::seed(
        &mut db,
        [class.base_str, class.base_dex, class.base_int],
        level,
        &config,
    );
    let bandit = config
        .text("bandit")
        .or(doc.meta.bandit.as_deref())
        .unwrap_or("None");
    constants::add_bandit(&mut db, bandit);
    let mut parser = ModParser::new();
    for node in spec.nodes.iter().filter_map(|id| tree.node(*id)) {
        let replaced = spec.overrides.iter().find(|over| over.node_id == node.id);
        add_node(&mut db, &mut parser, node, replaced);
    }
    add_masteries(&mut db, &mut parser, tree, spec);
    let options = ParseOptions {
        bases: gear::item_bases(data),
        ..ParseOptions::default()
    };
    let mut item_entries: Vec<_> = gear::equipped(doc, spec)
        .into_iter()
        .map(|(slot, raw)| gear::process(&slot, raw, data, &options, &mut parser))
        .collect();
    item_entries = gear::filter_abyssal(item_entries);
    let adorned_inc: f64 = item_entries
        .iter()
        .flat_map(|(_, _, mods)| mods)
        .filter(|m| m.name == "CorruptedMagicJewelEffect" && m.mod_type == ModType::Inc)
        .filter_map(|m| m.value.as_number())
        .sum();
    gear::apply_jewel_scaling(&db, &mut item_entries, adorned_inc);
    cluster::apply(&mut db, &mut parser, tree, spec, &item_entries);
    let mut items = Vec::with_capacity(item_entries.len());
    for (slot_item, _, mods) in item_entries {
        for m in mods {
            db.add_mod(m);
        }
        items.push(slot_item);
    }
    weapon_conditions(&mut db, &items);
    add_custom_mods(&mut db, &mut parser, &config);
    apply_config(&mut db, &mut enemy_db, &config);
    let enemy_level = enemy::level(&config, level, constants);
    if constants
        .and_then(|c| c.misc_const("pinnacleBossDPSMult"))
        .is_some()
        && config.text("enemyIsBoss").unwrap_or("Pinnacle") != "None"
    {
        db.add_mod(Mod::number("WarcryPower", ModType::Base, 20.0).with_source("Boss"));
        db.state.set_multiplier("EnemyPower", 20.0);
    }
    flasks::apply(&mut db, doc, data, &options, &mut parser);
    let enemy = enemy::Enemy::from_config_with_constants(&config, enemy_level, constants);
    Ok(Env {
        db,
        enemy_db,
        config,
        enemy_level,
        enemy,
        class_id: class.id,
        gear: items,
        doc,
        data,
        constants,
    })
}
