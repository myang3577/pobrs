//! Passive tree allocation (`PassiveSpec.lua` upstream).

mod annotations;
mod choices;
mod class;
mod connection;
mod extra_radius;
mod geometry;
mod node_tooltip;
#[cfg(test)]
mod node_tooltip_tests;
mod radius;
mod timeless;

use std::borrow::Cow;
use std::collections::BTreeSet;

use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType, ModValue};
use pob_data_gen::constants::Poe2CharacterConstants;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};

pub use annotations::passive_tree_annotations;
pub use class::spec_class;
pub use connection::{disconnected_nodes, unconnected_nodes};
pub use geometry::jewel_radii;
pub use node_tooltip::{node_granted_skills, unsupported_stat_lines};
pub(super) use radius::RadiusLine;
use radius::{RadiusJewels, socketed_radii};
use timeless::over_limit_sockets;
pub use timeless::{
    TimelessJewelKind, TimelessSeedScan, TimelessSockets, timeless_conqueror, timeless_jewel_kinds,
};

use super::Poe2GameData;
use super::buffs::scale_one;
use super::items::{SlotUnlocks, apply_jewel};
use super::setup::{Env, active_item_set};
use crate::mod_parser::{ModParser, ParseResult, keystone_mods};

/// Stat line of a small attribute node before the spec chooses an attribute option.
const ANY_ATTRIBUTE: &str = "to any Attribute";

/// Returns the active spec of `doc`.
pub(super) fn active_spec(doc: &BuildDocument) -> Option<&TreeSpec> {
    let index = usize::try_from(doc.active_spec).ok()?.checked_sub(1)?;
    doc.specs.get(index).or_else(|| doc.specs.first())
}

/// Allocated sockets of the active weapon set whose jewels are not over their `Limited to`
/// count, and the limit key of each jewel that is over it. With `ignore_limits`, every allocated
/// socket of the weapon set.
fn active_sockets(
    doc: &BuildDocument,
    spec: &TreeSpec,
    skipped: &BTreeSet<u32>,
    ignore_limits: bool,
    parser: &ModParser,
) -> (BTreeSet<u32>, Vec<String>) {
    let mut active: BTreeSet<u32> = spec
        .nodes
        .iter()
        .filter(|id| !skipped.contains(id))
        .copied()
        .collect();
    if ignore_limits {
        return (active, Vec::new());
    }
    let over_limit = over_limit_sockets(doc, spec, &active, parser);
    for socket in over_limit.keys() {
        active.remove(socket);
    }
    (active, over_limit.into_values().collect())
}

/// Adds the mods of the allocated nodes and the jewels in allocated sockets.
pub(super) fn apply_tree(env: &mut Env, doc: &BuildDocument, game: Poe2GameData<'_>) {
    let Poe2GameData {
        tree,
        data,
        parser,
        conquest_source,
        ..
    } = game;
    let Some(spec) = active_spec(doc) else {
        env.warnings
            .push("build has no passive tree spec".to_owned());
        return;
    };
    count_notables(env, tree, spec);
    let skipped = spec.inactive_weapon_set_nodes(env.weapon_set);
    let ignore_limits = env.config.flag("ignoreJewelLimits").unwrap_or(false);
    let (item_sockets, over_limit) = active_sockets(doc, spec, &skipped, ignore_limits, parser);
    env.calc_warnings.jewel_limit = over_limit;
    let (small_percent, time_lost_radius_inc) =
        tree_node_inc_totals(tree, doc, spec, &skipped, parser);
    let original = conquest_source.and_then(|source| {
        let spec = active_spec(source)?;
        let skipped = spec.inactive_weapon_set_nodes(env.weapon_set);
        let (active, _) = active_sockets(source, spec, &skipped, ignore_limits, parser);
        Some(socketed_radii(
            source,
            spec,
            (tree, data, parser),
            &active,
            0.0,
        ))
    });
    let jewels = RadiusJewels::collect(
        doc,
        spec,
        (tree, data, parser),
        (&item_sockets, original),
        time_lost_radius_inc,
    );
    env.conquered_passives = jewels.replaced_passives(tree, data);
    for id in spec.nodes.iter().filter(|id| !skipped.contains(id)) {
        let Some(node) = tree.node(*id) else {
            env.warnings
                .push(format!("allocated node {id} is not in the tree"));
            continue;
        };
        if choices::counts(spec, tree, node) && env.allocated_nodes.insert(*id) {
            let node = switched_node(doc, node);
            apply_node(env, (spec, tree), &node, (&jewels, data), small_percent);
        }
    }
    for node in jewels.granted_nodes(tree, &env.allocated_nodes) {
        let node = switched_node(doc, node);
        apply_node(env, (spec, tree), &node, (&jewels, data), small_percent);
    }
    env.radius_explode_sources = extra_radius::radius_explode_sources(
        doc,
        (tree, data, parser),
        &jewels,
        &env.allocated_nodes,
        small_percent,
    );
    for (socket, item_id) in &spec.sockets {
        if item_sockets.contains(socket) {
            apply_jewel(env, doc, data, *item_id);
        }
    }
}

/// Sets the numbers of allocated notables that modifiers count. The connected notables of Smith's
/// Masterwork are the ones flagged `apply_to_armour` (`PassiveSpec.lua:2018`,
/// `CalcSetup.lua:1119-1163`).
fn count_notables(env: &mut Env, tree: &PassiveTreeData, spec: &TreeSpec) {
    let notables = || {
        let nodes = spec.nodes.iter().filter_map(|id| tree.node(*id));
        nodes.filter(|node| node.kind == NodeKind::Notable)
    };
    let counts = [
        ("Multiplier:AllocatedNotable", notables().count()),
        (
            "Multiplier:AllocatedConnectedNotable",
            notables().filter(|node| node.apply_to_armour).count(),
        ),
    ];
    for (name, count) in counts {
        let count = f64::from(u32::try_from(count).unwrap_or(u32::MAX));
        if count > 0.0 {
            env.db.add_mod(Mod::number(name, ModType::Base, count));
        }
    }
}

/// Returns the node with the stats of its class or ascendancy option, if it is switchable
/// (`PassiveSpec.lua:1518-1522`), or of the variant that the spec chose for it. The class option
/// wins over the ascendancy option.
fn switched_node<'a>(doc: &BuildDocument, node: &'a TreeNode) -> Cow<'a, TreeNode> {
    let option = [&doc.meta.class_name, &doc.meta.ascend_class_name]
        .into_iter()
        .flatten()
        .find_map(|name| node.options.get(name))
        .map(|option| (&option.name, &option.stats));
    let variant = active_spec(doc)
        .and_then(|spec| choices::chosen_variant(spec, node))
        .map(|variant| (&variant.name, &variant.stats));
    match variant.or(option) {
        Some((name, stats)) => Cow::Owned(TreeNode {
            name: name.clone(),
            stats: stats.clone(),
            ..node.clone()
        }),
        None => Cow::Borrowed(node),
    }
}

/// Visits each parsed modifier of every allocated passive node in the active weapon set.
fn for_each_allocated_node_mod(
    tree: &PassiveTreeData,
    doc: &BuildDocument,
    spec: &TreeSpec,
    skipped: &BTreeSet<u32>,
    parser: &ModParser,
    mut visit: impl FnMut(Mod),
) {
    for node in spec
        .nodes
        .iter()
        .filter(|id| !skipped.contains(id))
        .filter_map(|id| tree.node(*id))
    {
        for stat in &switched_node(doc, node).stats {
            for line in stat.split('\n').filter(|line| !line.is_empty()) {
                for m in parser.parse_mod_with_source(line, "").mods {
                    visit(m);
                }
            }
        }
    }
}

/// Sums of `SmallPassiveSkillEffect` and `NonUniqueTimeLostJewelRadius` (`INC`) from allocated
/// passive nodes (`CalcSetup.lua:422`, `CalcSetup.lua:1299`).
pub(super) fn tree_node_inc_totals(
    tree: &PassiveTreeData,
    doc: &BuildDocument,
    spec: &TreeSpec,
    skipped: &BTreeSet<u32>,
    parser: &ModParser,
) -> (f64, f64) {
    let mut small = 0.0;
    let mut time_lost = 0.0;
    for_each_allocated_node_mod(tree, doc, spec, skipped, parser, |m| {
        if m.mod_type != ModType::Inc {
            return;
        }
        let Some(val) = m.value.as_number() else {
            return;
        };
        match m.name.as_str() {
            "SmallPassiveSkillEffect" => small += val,
            "NonUniqueTimeLostJewelRadius" => time_lost += val,
            _ => {}
        }
    });
    (small, time_lost)
}

/// Equipment slots unlocked by allocated passive nodes (`PassiveSpec.lua:1334-1340`) and the
/// active item set.
pub(super) fn tree_slot_flags(
    tree: &PassiveTreeData,
    doc: &BuildDocument,
    spec: &TreeSpec,
    skipped: &BTreeSet<u32>,
    (character, parser): (&Poe2CharacterConstants, &ModParser),
) -> SlotUnlocks {
    let mut unlocks = SlotUnlocks {
        third_ring: false,
        weapon_sets: 0,
        prosperos_coins: false,
    };
    let mut additional_set = false;
    for_each_allocated_node_mod(tree, doc, spec, skipped, parser, |m| {
        if m.mod_type != ModType::Flag || m.value != ModValue::Bool(true) {
            return;
        }
        match m.name.as_str() {
            "AdditionalRingSlot" => unlocks.third_ring = true,
            "AdditionalWeaponSet" => additional_set = true,
            "EnableProsperosCoins" => unlocks.prosperos_coins = true,
            _ => {}
        }
    });
    let third_set_active = active_item_set(doc).is_some_and(|set| set.weapon_set == 3);
    unlocks.weapon_sets = character.weapon_set_count(third_set_active, additional_set);
    unlocks
}

/// Nodes that belong only to weapon sets that the item set does not use.
fn inactive_weapon_set_nodes(doc: &BuildDocument, spec: &TreeSpec) -> BTreeSet<u32> {
    let active = active_item_set(doc).map_or(1, |set| set.weapon_set);
    spec.inactive_weapon_set_nodes(active)
}

fn add_keystone_mods(env: &mut Env, id: u32, name: &str, source: &str) {
    env.applied_keystones.insert(id);
    env.db.add_list(
        &keystone_mods(name)
            .into_iter()
            .map(|m| m.with_source(source))
            .collect::<Vec<_>>(),
    );
}

fn apply_node(
    env: &mut Env,
    spec: (&TreeSpec, &PassiveTreeData),
    node: &TreeNode,
    (jewels, data): (&RadiusJewels, &GameDataBundle),
    small: f64,
) {
    let source = format!("Tree:{}", node.name);
    let effects = jewels.effects_for(node, small, data);
    if node.kind == NodeKind::Keystone && effects.replacement.is_none() {
        add_keystone_mods(env, node.id, &node.name, &source);
    }
    let effective = own_lines(spec, node, effects.replacement);
    record_granted_skills(env, node.id, &effective);
    add_node_lines(env, &effective, &source, effects.scale);
    for (line, jewel_source) in &effects.lines {
        let result = env.parser.parse_mod_with_source(line, jewel_source);
        add_scaled(env, &result, line, effects.scale);
    }
}

/// Records the skills that the lines of node `id` grant (`node.grantedSkills`,
/// `CalcSetup.lua:309-330`).
fn record_granted_skills(env: &mut Env, id: u32, lines: &[String]) {
    let granted = lines
        .iter()
        .flat_map(|stat| stat.split('\n'))
        .flat_map(|line| env.parser.parse_mod(line).mods)
        .filter(|modifier| modifier.name == "ExtraSkill")
        .map(|modifier| (id, modifier));
    env.tree_granted_skills.extend(granted);
}

/// The stat lines of a node of the spec: those of the jewel that replaces it, or else those of its
/// tattoo, of the attribute option that the spec chose, or of the tree (`node.modList`). An
/// attribute node without an option has no effect.
fn own_lines(
    (spec, tree): (&TreeSpec, &PassiveTreeData),
    node: &TreeNode,
    replacement: Option<Vec<String>>,
) -> Vec<String> {
    if let Some(lines) = replacement {
        return lines;
    }
    if let Some(replaced) = spec.overrides.iter().find(|o| o.node_id == node.id) {
        return replaced.lines.clone();
    }
    if !choices::is_attribute_node(node) {
        return node.stats.clone();
    }
    choices::attribute_option(spec, tree, node).map_or_else(Vec::new, |option| option.stats.clone())
}

/// Adds a parse result with its numbers scaled by `scale` (`ModStore:ScaleAddList`).
fn add_scaled(env: &mut Env, result: &ParseResult, line: &str, scale: f64) {
    if result.is_complete() && (scale - 1.0).abs() > f64::EPSILON {
        for modifier in &result.mods {
            let scaled = scale_one(env, modifier.clone(), scale);
            env.db.add_mod(scaled);
        }
    } else {
        env.add_parsed(result, line);
    }
}

/// Adds the stat lines of a node. A stat with line breaks gives one line for each part
/// (`PassiveTree.lua:483-491`). A line that the parser cannot fully read is joined with the lines
/// after it, because the tree data wraps long stats (`PassiveTree.lua:495`).
fn add_node_lines(env: &mut Env, stats: &[String], source: &str, scale: f64) {
    let lines: Vec<&str> = stats
        .iter()
        .flat_map(|stat| stat.split('\n'))
        .filter(|line| !line.is_empty())
        .collect();
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index];
        let result = env.parser.parse_mod_with_source(line, source);
        index += 1;
        if !result.is_complete() {
            let mut combined = line.to_owned();
            let joined = lines[index..]
                .iter()
                .enumerate()
                .find_map(|(offset, next)| {
                    combined = format!("{combined} {next}");
                    let result = env.parser.parse_mod_with_source(&combined, source);
                    result.is_complete().then_some((offset + 1, result))
                });
            if let Some((used, result)) = joined {
                index += used;
                add_scaled(env, &result, &combined, scale);
                continue;
            }
        }
        add_scaled(env, &result, line, scale);
    }
}

/// The regular notable or keystone that an `Allocates <name>` line allocates.
fn allocated_node<'a>(tree: &'a PassiveTreeData, name: &str) -> Option<&'a TreeNode> {
    tree.nodes.iter().find(|n| {
        n.name.eq_ignore_ascii_case(name.trim())
            && ((n.kind == NodeKind::Notable && n.ascendancy_name.is_none())
                || n.kind == NodeKind::Keystone)
    })
}

/// Adds the notables and keystones granted by items or modifiers. A conquered one gives what the
/// timeless jewel makes of it.
pub(super) fn apply_allocates(
    env: &mut Env,
    tree: &PassiveTreeData,
    exclude_granted_node: Option<u32>,
) {
    let entries = env.db.tabulate(
        Some(ModType::List),
        &["GrantedPassive"],
        &EvalConfig::default(),
    );
    for entry in entries {
        if let ModValue::Text(name) = entry.value {
            env.allocates.push(name);
        }
    }
    for name in std::mem::take(&mut env.allocates) {
        let Some(node) = allocated_node(tree, &name) else {
            env.warnings
                .push(format!("allocated notable {name} is not in the tree"));
            continue;
        };
        if Some(node.id) == exclude_granted_node || !env.allocated_nodes.insert(node.id) {
            continue;
        }
        let source = format!("Tree:{name}");
        let conquered = env.conquered_passives.remove(&node.id);
        if node.kind == NodeKind::Keystone && conquered.is_none() {
            add_keystone_mods(env, node.id, &node.name, &source);
        }
        let lines = conquered.as_ref().unwrap_or(&node.stats);
        add_node_lines(env, lines, &source, 1.0);
    }
}

/// Merges stats of keystones granted via items, jewels, or config (`CalcPerform.lua:147-157`).
pub(super) fn apply_pending_keystones(env: &mut Env, tree: &PassiveTreeData) {
    let entries = env
        .db
        .tabulate(Some(ModType::List), &["Keystone"], &EvalConfig::default());
    for entry in entries {
        let ModValue::Text(ref name) = entry.value else {
            continue;
        };
        let Some(node) = tree
            .nodes
            .iter()
            .find(|n| n.kind == NodeKind::Keystone && n.name == *name)
        else {
            continue;
        };
        if !env.applied_keystones.insert(node.id) {
            continue;
        }
        let source = entry
            .source_mod
            .source
            .clone()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("Tree:{name}"));
        add_node_lines(env, &node.stats, &source, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calc::skill::minions::list_entry_mod;

    #[test]
    fn passive_effect_scales_the_modifiers_of_minions() -> Result<(), serde_json::Error> {
        let parser = ModParser::empty();
        let mut env = Env::new(&pob_fixtures::poe2_constants()?, &parser);
        let line = "Minions have 25% increased maximum Life";
        let result = env.parser.parse_mod_with_source(line, "Tree:30523");
        add_scaled(&mut env, &result, line, 1.2);

        let cfg = EvalConfig::default();
        let values: Vec<_> = env
            .db
            .tabulate(Some(ModType::List), &["MinionModifier"], &cfg)
            .into_iter()
            .filter_map(|entry| list_entry_mod(&env.db, entry.source_mod, &cfg, "Wolf"))
            .map(|modifier| (modifier.name, modifier.value))
            .collect();
        assert_eq!(values, [("Life".to_owned(), ModValue::Number(30.0))]);
        Ok(())
    }

    #[test]
    fn each_line_of_a_stat_with_line_breaks_is_read() -> Result<(), serde_json::Error> {
        let parser = ModParser::empty();
        let mut env = Env::new(&pob_fixtures::poe2_constants()?, &parser);
        let stats = [
            "You can use Grenade Skills with any Main Hand Martial Weapon\n\nGrenade Skills require consuming 10 Mana Flask charges",
            // Mana Flask nodes of the 1.0 tree wrap the condition onto the next line.
            "20% of Damage is taken from Mana before Life if you've\nused a Mana Flask in the past 8 seconds",
        ]
        .map(str::to_owned);
        add_node_lines(&mut env, &stats, "Tree:1", 1.0);
        let cfg = EvalConfig::default();
        assert!(env.db.flag(&["GrenadesUseMainHandMartialWeapon"], &cfg));
        let taken = |env: &Env| {
            env.db
                .sum(ModType::Base, &["DamageTakenFromManaBeforeLife"], &cfg)
        };
        assert_eq!(taken(&env), 0.0);
        env.db.state.set_condition("UsingManaFlask", true);
        assert_eq!(taken(&env), 20.0);
        Ok(())
    }
}
