//! Equipped item and skill group comparison of the active sets.

use std::collections::BTreeMap;

use super::types::{DiffKind, GemDiff, ItemDiffSummary, ItemSlotDiff, SkillGroupDiff};
use crate::build_xml::{BuildDocument, GemSpec, RawItem, SkillGroup};

/// Rarities whose item text has a name line and then a base type line.
const NAMED_RARITIES: &[&str] = &["RARE", "UNIQUE", "RELIC"];

/// Returns the active item set slots with an item, by slot name. Falls back to the first set when
/// no set has the active ID, as the engines do.
fn equipped_slots(doc: &BuildDocument) -> BTreeMap<&str, u32> {
    let set = doc
        .item_sets
        .iter()
        .find(|set| set.id == doc.active_item_set)
        .or_else(|| doc.item_sets.first());
    set.map_or_default(|set| {
        set.slots
            .iter()
            .filter(|slot| slot.item_id != 0)
            .map(|slot| (slot.name.as_str(), slot.item_id))
            .collect()
    })
}

fn find_item(doc: &BuildDocument, id: u32) -> Option<&RawItem> {
    doc.items.iter().find(|item| item.id == id)
}

/// Whether two items are the same apart from their IDs.
fn same_item(base: &RawItem, target: &RawItem) -> bool {
    base.text == target.text
        && base.mod_ranges == target.mod_ranges
        && [
            (base.variant, target.variant),
            (base.variant_alt, target.variant_alt),
            (base.variant_alt2, target.variant_alt2),
            (base.variant_alt3, target.variant_alt3),
            (base.variant_alt4, target.variant_alt4),
            (base.variant_alt5, target.variant_alt5),
        ]
        .iter()
        .all(|(a, b)| a == b)
}

/// Reads `(rarity, name, base name)` from the head of item text.
fn item_identity(text: &str) -> (Option<String>, Option<String>, Option<String>) {
    let mut lines = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("Item Class:"));
    let mut next = lines.next();
    let rarity = next
        .and_then(|line| line.strip_prefix("Rarity:"))
        .map(|rarity| rarity.trim().to_ascii_uppercase());
    if rarity.is_some() {
        next = lines.next();
    }
    let name = next.map(str::to_owned);
    let base_name = if rarity
        .as_deref()
        .is_some_and(|rarity| NAMED_RARITIES.contains(&rarity))
    {
        lines.next().map(str::to_owned)
    } else {
        name.clone()
    };
    (rarity, name, base_name)
}

fn item_summary(doc: &BuildDocument, item_id: u32, raw_text_changed: bool) -> ItemDiffSummary {
    let (rarity, name, base_name) =
        find_item(doc, item_id).map_or((None, None, None), |item| item_identity(&item.text));
    ItemDiffSummary {
        item_id,
        name,
        base_name,
        rarity,
        raw_text_changed,
    }
}

/// Compares the equipped items of the active item sets slot by slot.
pub(super) fn item_slot_diffs(base: &BuildDocument, target: &BuildDocument) -> Vec<ItemSlotDiff> {
    let base_slots = equipped_slots(base);
    let target_slots = equipped_slots(target);
    let mut names: Vec<&str> = base_slots
        .keys()
        .chain(target_slots.keys())
        .copied()
        .collect();
    names.sort_unstable();
    names.dedup();
    names
        .into_iter()
        .filter_map(|slot| {
            let base_id = base_slots.get(slot).copied();
            let target_id = target_slots.get(slot).copied();
            let base_item = base_id.and_then(|id| find_item(base, id));
            let target_item = target_id.and_then(|id| find_item(target, id));
            let unchanged = match (base_item, target_item) {
                (Some(a), Some(b)) => same_item(a, b),
                _ => base_id.is_some() == target_id.is_some() && base_item == target_item,
            };
            if unchanged {
                return None;
            }
            let text_changed =
                base_item.map(|item| &item.text) != target_item.map(|item| &item.text);
            Some(ItemSlotDiff {
                slot: slot.to_owned(),
                kind: DiffKind::of(base_id.is_some(), target_id.is_some())?,
                base_summary: base_id.map(|id| item_summary(base, id, text_changed)),
                target_summary: target_id.map(|id| item_summary(target, id, text_changed)),
            })
        })
        .collect()
}

/// Returns the groups of the active skill set, falling back to the first set.
fn active_groups(doc: &BuildDocument) -> &[SkillGroup] {
    doc.skill_sets
        .iter()
        .find(|set| set.id == doc.active_skill_set)
        .or_else(|| doc.skill_sets.first())
        .map_or(&[], |set| set.groups.as_slice())
}

fn gem_diff(base: Option<&GemSpec>, target: Option<&GemSpec>) -> Option<GemDiff> {
    let kind = DiffKind::of(base.is_some(), target.is_some())?;
    let name = target.or(base)?.name_spec.clone();
    Some(GemDiff {
        name,
        kind,
        base_level: base.and_then(|gem| gem.level),
        target_level: target.and_then(|gem| gem.level),
        base_quality: base.and_then(|gem| gem.quality),
        target_quality: target.and_then(|gem| gem.quality),
        base_enabled: base.map(|gem| gem.enabled),
        target_enabled: target.map(|gem| gem.enabled),
    })
}

/// Matches gems by name in order and lists the gems that differ.
fn gem_diffs(base: &[GemSpec], target: &[GemSpec]) -> Vec<GemDiff> {
    let mut used = vec![false; target.len()];
    let mut diffs = Vec::new();
    for gem in base {
        let matched = target
            .iter()
            .enumerate()
            .position(|(i, other)| !used[i] && other.name_spec == gem.name_spec);
        let other = matched.map(|i| {
            used[i] = true;
            &target[i]
        });
        if other != Some(gem) {
            diffs.extend(gem_diff(Some(gem), other));
        }
    }
    let added = target.iter().zip(&used).filter(|(_, used)| !**used);
    diffs.extend(added.filter_map(|(gem, _)| gem_diff(None, Some(gem))));
    diffs
}

fn group_label(group: &SkillGroup, index: usize) -> String {
    group
        .label
        .as_deref()
        .map(str::trim)
        .filter(|label| !label.is_empty())
        .or_else(|| group.gems.first().map(|gem| gem.name_spec.as_str()))
        .map_or_else(|| format!("Group {index}"), str::to_owned)
}

fn group_diff(
    index: usize,
    base: Option<&SkillGroup>,
    target: Option<&SkillGroup>,
) -> Option<SkillGroupDiff> {
    let kind = DiffKind::of(base.is_some(), target.is_some())?;
    Some(SkillGroupDiff {
        index,
        label: group_label(target.or(base)?, index),
        kind,
        base_enabled: base.map(|group| group.enabled),
        target_enabled: target.map(|group| group.enabled),
        base_full_dps: base.map(|group| group.include_in_full_dps),
        target_full_dps: target.map(|group| group.include_in_full_dps),
        gem_diffs: gem_diffs(
            base.map_or(&[], |group| group.gems.as_slice()),
            target.map_or(&[], |group| group.gems.as_slice()),
        ),
    })
}

/// Compares the groups of the active skill sets by position.
pub(super) fn skill_group_diffs(
    base: &BuildDocument,
    target: &BuildDocument,
) -> Vec<SkillGroupDiff> {
    let base = active_groups(base);
    let target = active_groups(target);
    (0..base.len().max(target.len()))
        .filter_map(|i| {
            let (a, b) = (base.get(i), target.get(i));
            if a == b {
                return None;
            }
            group_diff(i + 1, a, b)
        })
        .collect()
}
