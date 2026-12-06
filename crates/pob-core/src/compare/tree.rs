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

/// Compares the allocations, masteries, weapon sets, and class of two tree specs.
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
