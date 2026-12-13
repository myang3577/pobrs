//! Equipped item and skill group comparison of the active sets.

use std::collections::BTreeMap;

use super::types::{DiffKind, GemDiff, ItemDiffSummary, ItemSlotDiff, SkillGroupDiff};
use crate::build_xml::{BuildDocument, GemSpec, ItemSet, RawItem, SkillGroup};

/// Rarities whose item text has a name line and then a base type line.
const NAMED_RARITIES: &[&str] = &["RARE", "UNIQUE", "RELIC"];

/// Separator line used between sections of item text.
const ITEM_SEPARATOR: &str = "--------";

/// Returns the active item set, falling back to the first set as the engines do.
fn active_item_set(doc: &BuildDocument) -> Option<&ItemSet> {
    super::active_set(&doc.item_sets, doc.active_item_set, |set| set.id)
}

/// Returns whether the active item set selects the second weapon set.
pub(super) fn use_second_weapon_set(doc: &BuildDocument) -> bool {
    active_item_set(doc).is_some_and(|set| set.use_second_weapon_set)
}

/// Returns the active item set slots and tree jewel sockets with an item, by slot name.
///
/// Duplicate slot names keep the last entry before removing `itemId == 0`, so a later empty
/// assignment clears an earlier one.
fn equipped_slots(doc: &BuildDocument) -> BTreeMap<String, (u32, Option<bool>)> {
    let mut slots: BTreeMap<String, (u32, Option<bool>)> =
        active_item_set(doc).map_or_default(|set| {
            set.slots
                .iter()
                .map(|slot| (slot.name.clone(), (slot.item_id, Some(slot.active))))
                .collect()
        });
    slots.retain(|_, (item_id, _)| *item_id != 0);
    if let Some(spec) = super::active_spec(doc) {
        for (&node_id, &item_id) in &spec.sockets {
            if item_id != 0 {
                slots.insert(format!("Jewel Socket {node_id}"), (item_id, None));
            }
        }
    }
    slots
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

/// Returns whether a line is a separator or item metadata header rather than a base type name.
fn is_item_header_or_separator(line: &str) -> bool {
    if line == ITEM_SEPARATOR || line.starts_with('{') {
        return true;
    }
    matches!(
        line.split_once(':'),
        Some((key, _))
            if !key.is_empty()
                && key
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, ' ' | '(' | ')'))
    )
}

/// Reads `(rarity, name, base name)` from the head of item text.
#[must_use]
pub fn item_identity(text: &str) -> (Option<String>, Option<String>, Option<String>) {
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
    while next == Some(ITEM_SEPARATOR) {
        next = lines.next();
    }
    let name = next.map(str::to_owned);
    let unidentified = text.lines().any(|line| line.trim() == "Unidentified");
    let has_base_line = !unidentified
        && rarity
            .as_deref()
            .is_some_and(|rarity| NAMED_RARITIES.contains(&rarity));
    let base_name = if has_base_line {
        lines
            .next()
            .filter(|line| !is_item_header_or_separator(line))
            .map(str::to_owned)
            .or_else(|| name.clone())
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

/// Compares the equipped items and tree jewel sockets of the active sets slot by slot.
pub(super) fn item_slot_diffs(base: &BuildDocument, target: &BuildDocument) -> Vec<ItemSlotDiff> {
    let base_slots = equipped_slots(base);
    let target_slots = equipped_slots(target);
    let mut names: Vec<&str> = base_slots
        .keys()
        .chain(target_slots.keys())
        .map(String::as_str)
        .collect();
    names.sort_unstable();
    names.dedup();
    names
        .into_iter()
        .filter_map(|slot| {
            let (base_id, base_active) = base_slots
                .get(slot)
                .copied()
                .map_or((None, None), |(id, active)| (Some(id), active));
            let (target_id, target_active) = target_slots
                .get(slot)
                .copied()
                .map_or((None, None), |(id, active)| (Some(id), active));
            let base_item = base_id.and_then(|id| find_item(base, id));
            let target_item = target_id.and_then(|id| find_item(target, id));
            let same_content = match (base_item, target_item) {
                (Some(a), Some(b)) => same_item(a, b),
                _ => base_id.is_some() == target_id.is_some() && base_item == target_item,
            };
            if same_content && base_active == target_active {
                return None;
            }
            let text_changed =
                base_item.map(|item| &item.text) != target_item.map(|item| &item.text);
            Some(ItemSlotDiff {
                slot: slot.to_owned(),
                kind: DiffKind::of(base_id.is_some(), target_id.is_some())?,
                base_summary: base_id.map(|id| item_summary(base, id, text_changed)),
                target_summary: target_id.map(|id| item_summary(target, id, text_changed)),
                base_active,
                target_active,
            })
        })
        .collect()
}

/// Returns the groups of the active skill set, falling back to the first set.
fn active_groups(doc: &BuildDocument) -> &[SkillGroup] {
    super::active_set(&doc.skill_sets, doc.active_skill_set, |set| set.id)
        .map_or(&[], |set| set.groups.as_slice())
}

fn gem_name(gem: &GemSpec) -> String {
    if !gem.name_spec.is_empty() {
        return gem.name_spec.clone();
    }
    gem.skill_id
        .clone()
        .or_else(|| gem.gem_id.clone())
        .unwrap_or_default()
}

/// Returns whether two gems identify the same gem entry for diff pairing.
fn same_gem_key(base: &GemSpec, target: &GemSpec) -> bool {
    if !base.name_spec.is_empty() || !target.name_spec.is_empty() {
        return base.name_spec == target.name_spec;
    }
    match (&base.skill_id, &target.skill_id) {
        (Some(a), Some(b)) => a == b,
        (None, None) => base.gem_id.is_some() && base.gem_id == target.gem_id,
        _ => false,
    }
}

fn gem_diff(base: Option<&GemSpec>, target: Option<&GemSpec>) -> Option<GemDiff> {
    let kind = DiffKind::of(base.is_some(), target.is_some())?;
    let name = gem_name(target.or(base)?);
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

/// Matches exact gems first, then remaining gems by name, and lists the gems that differ.
fn gem_diffs(base: &[GemSpec], target: &[GemSpec]) -> Vec<GemDiff> {
    let mut matched_base = vec![false; base.len()];
    let mut used_target = vec![false; target.len()];
    for (i, gem) in base.iter().enumerate() {
        if let Some(j) = target
            .iter()
            .enumerate()
            .position(|(j, other)| !used_target[j] && other == gem)
        {
            matched_base[i] = true;
            used_target[j] = true;
        }
    }
    let mut diffs = Vec::new();
    for (i, gem) in base.iter().enumerate() {
        if matched_base[i] {
            continue;
        }
        let other = target
            .iter()
            .enumerate()
            .position(|(j, other)| !used_target[j] && same_gem_key(gem, other))
            .map(|j| {
                used_target[j] = true;
                &target[j]
            });
        diffs.extend(gem_diff(Some(gem), other));
    }
    let added = target.iter().zip(&used_target).filter(|(_, used)| !**used);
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

/// Group fields that affect calculations, so every field except `label`, `gems`, `unmodelled`, and
/// the choice of the Calcs tab.
/// The full destructure makes a new `SkillGroup` field a compile error here.
fn group_settings(group: &SkillGroup) -> impl PartialEq + '_ {
    let SkillGroup {
        slot,
        enabled,
        label: _,
        source,
        imbued_support,
        main_active_skill,
        main_active_skill_calcs: _,
        include_in_full_dps,
        group_count,
        weapon_sets,
        gems: _,
        unmodelled: _,
    } = group;
    (
        slot,
        enabled,
        source,
        imbued_support,
        main_active_skill,
        include_in_full_dps,
        group_count,
        weapon_sets,
    )
}

fn group_diff(
    index: usize,
    base: Option<&SkillGroup>,
    target: Option<&SkillGroup>,
) -> Option<SkillGroupDiff> {
    let kind = DiffKind::of(base.is_some(), target.is_some())?;
    let base_enabled = base.map(|group| group.enabled);
    let target_enabled = target.map(|group| group.enabled);
    let base_full_dps = base.map(|group| group.include_in_full_dps);
    let target_full_dps = target.map(|group| group.include_in_full_dps);
    let gem_diffs = gem_diffs(
        base.map_or(&[], |group| group.gems.as_slice()),
        target.map_or(&[], |group| group.gems.as_slice()),
    );
    // A label change or a gem reorder alone does not change calculations.
    let settings_changed = matches!(
        (base, target),
        (Some(a), Some(b)) if group_settings(a) != group_settings(b)
    );
    if kind == DiffKind::Changed && !settings_changed && gem_diffs.is_empty() {
        return None;
    }
    Some(SkillGroupDiff {
        index,
        label: group_label(target.or(base)?, index),
        kind,
        base_enabled,
        target_enabled,
        base_full_dps,
        target_full_dps,
        gem_diffs,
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
