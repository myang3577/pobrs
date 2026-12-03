//! Passive tree allocation (`PassiveSpec.lua` upstream).

use std::collections::BTreeSet;

use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_core::mod_db::{EvalConfig, ModStore, ModType, ModValue};
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};

use super::items::apply_jewel;
use super::setup::{Env, active_item_set};
use crate::mod_parser::{keystone_mods, parse_mod_with_source};

/// Stat line of a small attribute node before an `AttributeOverride` picks the attribute.
const ANY_ATTRIBUTE: &str = "to any Attribute";

/// Returns the active spec of `doc`.
pub(super) fn active_spec(doc: &BuildDocument) -> Option<&TreeSpec> {
    let index = usize::try_from(doc.active_spec).ok()?.checked_sub(1)?;
    doc.specs.get(index).or_else(|| doc.specs.first())
}

/// Adds the mods of the allocated nodes and the jewels in allocated sockets.
pub(super) fn apply_tree(env: &mut Env, doc: &BuildDocument, tree: &PassiveTreeData) {
    let Some(spec) = active_spec(doc) else {
        env.warnings
            .push("build has no passive tree spec".to_owned());
        return;
    };
    let skipped = inactive_weapon_set_nodes(doc, spec);
    for id in spec.nodes.iter().filter(|id| !skipped.contains(id)) {
        let Some(node) = tree.node(*id) else {
            env.warnings
                .push(format!("allocated node {id} is not in the tree"));
            continue;
        };
        if env.allocated_nodes.insert(*id) {
            apply_node(env, spec, node);
        }
    }
    let allocated: BTreeSet<u32> = spec.nodes.iter().copied().collect();
    for (socket, item_id) in &spec.sockets {
        if allocated.contains(socket) && !skipped.contains(socket) {
            apply_jewel(env, doc, *item_id);
        }
    }
}

/// Nodes that belong only to the weapon set that the item set does not use.
fn inactive_weapon_set_nodes(doc: &BuildDocument, spec: &TreeSpec) -> BTreeSet<u32> {
    let second = active_item_set(doc).is_some_and(|set| set.use_second_weapon_set);
    let (active, other) = if second { (2, 1) } else { (1, 2) };
    let in_active: BTreeSet<u32> = spec
        .weapon_sets
        .get(&active)
        .into_iter()
        .flatten()
        .copied()
        .collect();
    spec.weapon_sets
        .get(&other)
        .into_iter()
        .flatten()
        .copied()
        .filter(|id| !in_active.contains(id))
        .collect()
}

fn add_keystone_mods(env: &mut Env, name: &str, source: &str) {
    env.applied_keystones.insert(name.to_owned());
    env.db.add_list(
        &keystone_mods(name)
            .into_iter()
            .map(|m| m.with_source(source))
            .collect::<Vec<_>>(),
    );
}

fn apply_node(env: &mut Env, spec: &TreeSpec, node: &TreeNode) {
    let source = format!("Tree:{}", node.name);
    if node.kind == NodeKind::Keystone {
        add_keystone_mods(env, &node.name, &source);
    }
    let replaced = spec.overrides.iter().find(|o| o.node_id == node.id);
    let lines = replaced.map_or(&node.stats, |o| &o.lines);
    let effective: Vec<String> = lines
        .iter()
        .filter_map(|line| match attribute_line(spec, node.id, line) {
            AttributeLine::Set(text) => Some(text),
            AttributeLine::Unset => None,
            AttributeLine::Other => Some(line.clone()),
        })
        .collect();
    add_node_lines(env, &effective, &source);
}

/// Adds the stat lines of a node. A line that the parser cannot fully read is joined with the
/// lines after it, because the tree data wraps long stats (`PassiveTree.lua:495`).
fn add_node_lines(env: &mut Env, lines: &[String], source: &str) {
    let mut index = 0;
    while index < lines.len() {
        let line = &lines[index];
        let result = parse_mod_with_source(line, source);
        index += 1;
        if !result.is_complete() {
            let mut combined = line.clone();
            let joined = lines[index..]
                .iter()
                .enumerate()
                .find_map(|(offset, next)| {
                    combined = format!("{combined} {next}");
                    let result = parse_mod_with_source(&combined, source);
                    result.is_complete().then_some((offset + 1, result))
                });
            if let Some((used, result)) = joined {
                index += used;
                env.add_parsed(&result, &combined);
                continue;
            }
        }
        env.add_parsed(&result, line);
    }
}

/// Result of reading a node line as a `+N to any Attribute` line.
enum AttributeLine {
    /// The line has another wording.
    Other,
    /// No override picks an attribute, so the line has no effect.
    Unset,
    /// The line, with the attribute that the override picked.
    Set(String),
}

fn attribute_line(spec: &TreeSpec, node: u32, line: &str) -> AttributeLine {
    let amount = line
        .trim_start_matches('+')
        .split_once(' ')
        .map(|(amount, _)| amount);
    let Some(amount) = amount.filter(|_| line.contains(ANY_ATTRIBUTE)) else {
        return AttributeLine::Other;
    };
    let name = spec.attribute_overrides.iter().find_map(|o| {
        if o.str_nodes.contains(&node) {
            Some("Strength")
        } else if o.dex_nodes.contains(&node) {
            Some("Dexterity")
        } else if o.int_nodes.contains(&node) {
            Some("Intelligence")
        } else {
            None
        }
    });
    name.map_or(AttributeLine::Unset, |name| {
        AttributeLine::Set(format!("+{amount} to {name}"))
    })
}

/// Adds the notables and keystones that items allocate by name.
pub(super) fn apply_allocates(env: &mut Env, tree: &PassiveTreeData) {
    for name in std::mem::take(&mut env.allocates) {
        let node = tree.nodes.iter().find(|n| {
            n.name == name
                && ((n.kind == NodeKind::Notable && n.ascendancy_name.is_none())
                    || n.kind == NodeKind::Keystone)
        });
        let Some(node) = node else {
            env.warnings
                .push(format!("allocated notable {name} is not in the tree"));
            continue;
        };
        if !env.allocated_nodes.insert(node.id) {
            continue;
        }
        let source = format!("Tree:{name}");
        if node.kind == NodeKind::Keystone {
            add_keystone_mods(env, &node.name, &source);
        }
        add_node_lines(env, &node.stats, &source);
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
        if !env.applied_keystones.insert(name.clone()) {
            continue;
        }
        let Some(node) = tree
            .nodes
            .iter()
            .find(|n| n.kind == NodeKind::Keystone && n.name == *name)
        else {
            continue;
        };
        let source = entry
            .source_mod
            .source
            .clone()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("Tree:{name}"));
        add_node_lines(env, &node.stats, &source);
    }
}
