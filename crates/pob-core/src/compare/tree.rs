//! Passive tree spec comparison.

use std::collections::{BTreeMap, BTreeSet};

use super::types::{MasteryChange, TreeSpecDiff, WeaponSetDiff};
use crate::build_xml::TreeSpec;

/// Returns `(added, removed, shared count)` of two node lists, ascending.
fn node_set_diff(base: &[u32], target: &[u32]) -> (Vec<u32>, Vec<u32>, usize) {
    let base: BTreeSet<u32> = base.iter().copied().collect();
    let target: BTreeSet<u32> = target.iter().copied().collect();
    let added = target.difference(&base).copied().collect();
    let removed = base.difference(&target).copied().collect();
    (added, removed, base.intersection(&target).count())
}

/// Mastery effects by node. A later duplicate node wins, as when upstream loads a spec.
fn mastery_map(effects: &[(u32, u32)]) -> BTreeMap<u32, u32> {
    effects.iter().copied().collect()
}

fn mastery_diff(base: &[(u32, u32)], target: &[(u32, u32)], diff: &mut TreeSpecDiff) {
    let base = mastery_map(base);
    let target = mastery_map(target);
    for (&node_id, &from_effect) in &base {
        match target.get(&node_id) {
            None => diff.removed_masteries.push((node_id, from_effect)),
            Some(&to_effect) if to_effect != from_effect => {
                diff.changed_masteries.push(MasteryChange {
                    node_id,
                    from_effect,
                    to_effect,
                });
            }
            Some(_) => {}
        }
    }
    diff.added_masteries = target
        .into_iter()
        .filter(|(node_id, _)| !base.contains_key(node_id))
        .collect();
}

fn weapon_set_diffs(
    base: &BTreeMap<u32, Vec<u32>>,
    target: &BTreeMap<u32, Vec<u32>>,
) -> Vec<WeaponSetDiff> {
    let numbers: BTreeSet<u32> = base.keys().chain(target.keys()).copied().collect();
    numbers
        .into_iter()
        .filter_map(|set_number| {
            let (added_nodes, removed_nodes, _) = node_set_diff(
                base.get(&set_number).map_or(&[], Vec::as_slice),
                target.get(&set_number).map_or(&[], Vec::as_slice),
            );
            (!added_nodes.is_empty() || !removed_nodes.is_empty()).then_some(WeaponSetDiff {
                set_number,
                added_nodes,
                removed_nodes,
            })
        })
        .collect()
}

/// What the user put on each node of `spec`: an attribute, a tattoo, or a runegraft.
fn override_map(spec: &TreeSpec) -> BTreeMap<u32, &str> {
    let attributes = spec.attribute_overrides.iter().flat_map(|entry| {
        [
            (&entry.str_nodes, "Strength"),
            (&entry.dex_nodes, "Dexterity"),
            (&entry.int_nodes, "Intelligence"),
        ]
    });
    let tattoos = spec
        .overrides
        .iter()
        .map(|entry| (entry.node_id, entry.name.as_deref().unwrap_or_default()));
    attributes
        .flat_map(|(nodes, name)| nodes.iter().map(move |&id| (id, name)))
        .chain(tattoos)
        .collect()
}

fn changed_overrides(base: &TreeSpec, target: &TreeSpec) -> Vec<u32> {
    let (base_map, target_map) = (override_map(base), override_map(target));
    let both: BTreeSet<u32> = base
        .nodes
        .iter()
        .copied()
        .filter(|id| target.nodes.contains(id))
        .collect();
    both.into_iter()
        .filter(|id| base_map.get(id) != target_map.get(id))
        .collect()
}

/// Jewel sockets that both specs allocate, with another jewel or with a jewel in one spec only
/// (`compareJewelsEqual` of upstream `PassiveTreeView.lua`). `same` tells whether two item IDs are
/// the same jewel.
pub(super) fn changed_jewels(
    base: &TreeSpec,
    target: &TreeSpec,
    same: impl Fn(u32, u32) -> bool,
) -> Vec<u32> {
    let sockets: BTreeSet<u32> = base
        .sockets
        .keys()
        .chain(target.sockets.keys())
        .copied()
        .collect();
    sockets
        .into_iter()
        .filter(|id| base.nodes.contains(id) && target.nodes.contains(id))
        .filter(|id| match (base.sockets.get(id), target.sockets.get(id)) {
            (Some(&from), Some(&to)) => !same(from, to),
            (from, to) => from.is_some() != to.is_some(),
        })
        .collect()
}

/// Compares the allocations, masteries, jewels, node overrides, weapon sets, and class of two tree
/// specs of one build.
///
/// The result lists what `target` adds to and removes from `base`. Node order and duplicate
/// node IDs in the specs do not change the result.
#[must_use]
pub fn compare_tree_specs(base: &TreeSpec, target: &TreeSpec) -> TreeSpecDiff {
    let (added_nodes, removed_nodes, shared_node_count) = node_set_diff(&base.nodes, &target.nodes);
    let mut diff = TreeSpecDiff {
        added_nodes,
        removed_nodes,
        shared_node_count,
        changed_overrides: changed_overrides(base, target),
        changed_jewels: changed_jewels(base, target, |from, to| from == to),
        weapon_set_diffs: weapon_set_diffs(&base.weapon_sets, &target.weapon_sets),
        class_changed: base.class_id != target.class_id,
        ascendancy_changed: base.ascend_class_id.unwrap_or(0)
            != target.ascend_class_id.unwrap_or(0)
            || base.secondary_ascend_class_id != target.secondary_ascend_class_id,
        ..TreeSpecDiff::default()
    };
    mastery_diff(&base.mastery_effects, &target.mastery_effects, &mut diff);
    diff
}
