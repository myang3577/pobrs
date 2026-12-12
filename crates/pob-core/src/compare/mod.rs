//! Structural comparison of two builds or two passive tree specs.
//!
//! The comparison is pure and deterministic: every list has a fixed order, and equal inputs give
//! an empty diff.

mod config_stats;
mod items_skills;
mod tree;
mod types;

use std::collections::BTreeMap;

pub use config_stats::stat_delta;
pub use items_skills::item_identity;
pub use tree::compare_tree_specs;
pub use types::{
    BuildDiff, ConfigInputDiff, DiffKind, GemDiff, ItemDiffSummary, ItemSlotDiff, MasteryChange,
    SkillGroupDiff, StatDelta, TreeSpecDiff, WeaponSetDiff,
};

use crate::build_xml::{BuildDocument, TreeSpec};

/// Returns the active tree spec: the 1-based `activeSpec` position, else the first spec.
fn active_spec(doc: &BuildDocument) -> Option<&TreeSpec> {
    usize::try_from(doc.active_spec)
        .ok()
        .and_then(|pos| pos.checked_sub(1))
        .and_then(|index| doc.specs.get(index))
        .or_else(|| doc.specs.first())
}

/// Returns the set with `active_id`, falling back to the first set as the engines do.
fn active_set<T>(sets: &[T], active_id: u32, id_of: fn(&T) -> u32) -> Option<&T> {
    sets.iter()
        .find(|set| id_of(set) == active_id)
        .or_else(|| sets.first())
}

/// Compares the active sets of two builds and, when both are given, their numeric stats.
///
/// The result lists what `target` changes relative to `base`. A build without a tree spec
/// compares as an empty spec. Builds of different games still compare, with
/// [`BuildDiff::same_game`] set to `false`.
#[must_use]
pub fn compare_builds(
    base: &BuildDocument,
    target: &BuildDocument,
    base_stats: Option<&BTreeMap<String, f64>>,
    target_stats: Option<&BTreeMap<String, f64>>,
) -> BuildDiff {
    let empty = TreeSpec::default();
    let (base_spec, target_spec) = (
        active_spec(base).unwrap_or(&empty),
        active_spec(target).unwrap_or(&empty),
    );
    let mut tree = compare_tree_specs(base_spec, target_spec);
    // Item IDs of two builds do not match, so the jewels compare by their text.
    let text = |doc: &BuildDocument, id: u32| {
        doc.items
            .iter()
            .find(|item| item.id == id)
            .map(|item| item.text.trim().to_owned())
    };
    tree.changed_jewels = tree::changed_jewels(base_spec, target_spec, |from, to| {
        text(base, from) == text(target, to)
    });
    let stats = match (base_stats, target_stats) {
        (Some(base), Some(target)) => config_stats::stat_deltas(base, target),
        _ => Vec::new(),
    };
    BuildDiff {
        same_game: base.game == target.game,
        level_base: base.meta.level,
        level_target: target.meta.level,
        use_second_weapon_set_base: items_skills::use_second_weapon_set(base),
        use_second_weapon_set_target: items_skills::use_second_weapon_set(target),
        tree,
        items: items_skills::item_slot_diffs(base, target),
        skills: items_skills::skill_group_diffs(base, target),
        config: config_stats::config_diffs(base, target),
        stats,
    }
}

#[cfg(test)]
mod diff_rules_tests;
#[cfg(test)]
mod jewel_tests;
#[cfg(test)]
mod tests;
