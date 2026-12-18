//! The pairs of socket groups, matched as upstream `CompareTab:DrawSkills` matches them: the most
//! similar groups first, by the share of gem names that they have in common.

use std::collections::HashSet;

use super::{GemEntry, GemStatus, GroupPair};
use crate::views::skill_views::SkillGroupView;

/// A gem of a group: its name and its index. The imbued support has no index.
struct ListedGem<'a> {
    name: &'a str,
    gem: Option<usize>,
}

/// The gems of a group, with its imbued support last (`getGemsWithImbued`).
fn listed_gems(group: Option<&SkillGroupView>) -> Vec<ListedGem<'_>> {
    let Some(group) = group else {
        return Vec::new();
    };
    group
        .gems
        .iter()
        .enumerate()
        .map(|(index, gem)| ListedGem {
            name: &gem.name_spec,
            gem: Some(index),
        })
        .chain(
            group
                .imbued_support
                .as_deref()
                .map(|name| ListedGem { name, gem: None }),
        )
        .collect()
}

/// The names of the gems, each once, in gem order.
fn unique_names<'a>(gems: &[ListedGem<'a>]) -> Vec<&'a str> {
    let mut seen = HashSet::new();
    gems.iter()
        .map(|gem| gem.name)
        .filter(|name| seen.insert(*name))
        .collect()
}

/// Shared names divided by all names (`groupSimilarity`).
fn similarity(left: &HashSet<&str>, right: &HashSet<&str>) -> f64 {
    let all = left.union(right).count();
    if all == 0 {
        return 0.;
    }
    let shared = left.intersection(right).count();
    #[expect(
        clippy::cast_precision_loss,
        reason = "Gem counts of a group are far below 2^52."
    )]
    let share = shared as f64 / all as f64;
    share
}

fn name_set(group: &SkillGroupView) -> HashSet<&str> {
    listed_gems(Some(group))
        .into_iter()
        .map(|gem| gem.name)
        .collect()
}

/// Greedy matching: the pairs that share a gem, the most similar first, each group in one pair at
/// most.
fn best_pairs(primary: &[SkillGroupView], compared: &[SkillGroupView]) -> Vec<(usize, usize)> {
    let other_sets: Vec<_> = compared.iter().map(name_set).collect();
    let mut scored: Vec<(usize, usize, f64)> = primary
        .iter()
        .enumerate()
        .flat_map(|(own, group)| {
            let names = name_set(group);
            other_sets
                .iter()
                .enumerate()
                .map(move |(other, set)| (own, other, similarity(&names, set)))
                .collect::<Vec<_>>()
        })
        .filter(|(_, _, score)| *score > 0.)
        .collect();
    scored.sort_by(|left, right| right.2.total_cmp(&left.2));
    let (mut own_matched, mut other_matched) = (HashSet::new(), HashSet::new());
    scored
        .into_iter()
        .filter(|(own, other, _)| {
            let free = !own_matched.contains(own) && !other_matched.contains(other);
            if free {
                own_matched.insert(*own);
                other_matched.insert(*other);
            }
            free
        })
        .map(|(own, other, _)| (own, other))
        .collect()
}

/// Matched pairs, then the groups of the active build, then the compared groups, alone.
fn match_groups(
    primary: &[SkillGroupView],
    compared: &[SkillGroupView],
) -> Vec<(Option<usize>, Option<usize>)> {
    let pairs = best_pairs(primary, compared);
    let own: HashSet<usize> = pairs.iter().map(|pair| pair.0).collect();
    let other: HashSet<usize> = pairs.iter().map(|pair| pair.1).collect();
    pairs
        .iter()
        .map(|(own, other)| (Some(*own), Some(*other)))
        .chain(
            (0..primary.len())
                .filter(|index| !own.contains(index))
                .map(|index| (Some(index), None)),
        )
        .chain(
            (0..compared.len())
                .filter(|index| !other.contains(index))
                .map(|index| (None, Some(index))),
        )
        .collect()
}

fn entry(name: &str, status: GemStatus, gem: Option<usize>) -> GemEntry {
    GemEntry {
        name: name.to_owned(),
        status,
        gem,
    }
}

/// One side of a pair: common gems in the order of the active build, the gems of this side only,
/// then the gems of the other side only, sorted.
fn side_gems(
    gems: &[ListedGem<'_>],
    common: &[&str],
    own: &HashSet<&str>,
    other: &[&str],
    both: bool,
) -> Vec<GemEntry> {
    let common_entries = common.iter().map(|name| {
        let gem = gems
            .iter()
            .find(|gem| gem.name == *name)
            .and_then(|gem| gem.gem);
        entry(name, GemStatus::Common, gem)
    });
    let other_set: HashSet<&str> = other.iter().copied().collect();
    let only = gems
        .iter()
        .filter(|gem| !other_set.contains(gem.name))
        .map(|gem| entry(gem.name, GemStatus::Additional, gem.gem));
    let mut missing: Vec<&str> = other
        .iter()
        .copied()
        .filter(|name| both && !own.contains(name))
        .collect();
    missing.sort_unstable();
    common_entries
        .chain(only)
        .chain(
            missing
                .into_iter()
                .map(|name| entry(name, GemStatus::Missing, None)),
        )
        .collect()
}

/// The aligned gems of both groups of a pair.
fn align_gems(
    own: Option<&SkillGroupView>,
    other: Option<&SkillGroupView>,
) -> (Vec<GemEntry>, Vec<GemEntry>) {
    let own_gems = listed_gems(own);
    let other_gems = listed_gems(other);
    let own_names = unique_names(&own_gems);
    let other_names = unique_names(&other_gems);
    let own_set: HashSet<&str> = own_names.iter().copied().collect();
    let other_set: HashSet<&str> = other_names.iter().copied().collect();
    let common: Vec<&str> = own_names
        .iter()
        .copied()
        .filter(|name| other_set.contains(name))
        .collect();
    let both = own.is_some() && other.is_some();
    (
        side_gems(&own_gems, &common, &own_set, &other_names, both),
        side_gems(&other_gems, &common, &other_set, &own_names, both),
    )
}

/// The pairs of groups that the Skills view shows, in order.
#[must_use]
pub fn group_pairs(primary: &[SkillGroupView], compared: &[SkillGroupView]) -> Vec<GroupPair> {
    match_groups(primary, compared)
        .into_iter()
        .map(|(own, other)| {
            let (primary_gems, compared_gems) = align_gems(
                own.and_then(|index| primary.get(index)),
                other.and_then(|index| compared.get(index)),
            );
            GroupPair {
                primary_index: own,
                compared_index: other,
                primary_gems,
                compared_gems,
            }
        })
        .collect()
}
