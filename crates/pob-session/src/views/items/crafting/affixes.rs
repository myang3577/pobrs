//! The affix drop-downs of a crafted item (upstream `ItemsTabClass:UpdateAffixControl`): their
//! entries, labels, the tier and roll of the "Roll:" slider, and the sliders of the values that
//! roll separately.

use pob_build::{
    AffixGroupOption, AffixSlotPatch, AffixSource, AffixType, ItemAffixSlot, families_overlap,
};

/// The steps of the "Roll:" slider.
pub const ROLL_STEPS: f64 = 1000.0;
/// The roll of a new affix and of an empty slot.
const DEFAULT_ROLL: f64 = 0.5;
/// The values of an affix that have a slider (upstream `maxRollCount`).
pub const MAX_ROLLS: usize = 4;
/// Upstream keeps a roll of 0 off the boundary, which would read as the tier below.
const LOWEST_ROLL: f64 = 1e-4;

/// Whether `source` is an affix pool that an item rolls from, without a special craft.
#[must_use]
pub const fn is_base_pool(source: AffixSource) -> bool {
    matches!(
        source,
        AffixSource::AbyssJewel
            | AffixSource::Charm
            | AffixSource::ClusterJewel
            | AffixSource::Explicit
            | AffixSource::Flask
            | AffixSource::Graft
            | AffixSource::Jewel
            | AffixSource::ProsperosCoin
            | AffixSource::Tincture
    )
}

/// The label of a prefix or a suffix.
#[must_use]
pub const fn affix_type_label(affix_type: AffixType) -> &'static str {
    match affix_type {
        AffixType::Prefix => "Prefix",
        AffixType::Suffix => "Suffix",
        AffixType::Corrupted => "Corrupted",
        AffixType::Implicit => "Implicit",
        AffixType::Exarch => "Exarch",
        AffixType::Eater => "Eater",
        AffixType::Synthesis => "Synthesis",
        AffixType::ScourgeUpside => "ScourgeUpside",
        AffixType::ScourgeDownside => "ScourgeDownside",
    }
}

/// The groups of `groups` that a slot of `affix_type` offers: the affix pools of the item.
#[must_use]
pub fn slot_groups(groups: &[AffixGroupOption], affix_type: AffixType) -> Vec<AffixGroupOption> {
    groups
        .iter()
        .filter(|group| group.affix_type == affix_type && is_base_pool(group.source))
        .cloned()
        .collect()
}

/// The key of a group in the drop-downs.
#[must_use]
pub fn group_key(group: &AffixGroupOption) -> String {
    format!("{:?}:{}", group.source, group.group)
}

/// The group of tier `tier_id`.
#[must_use]
pub fn group_of_tier<'a>(
    groups: &'a [AffixGroupOption],
    tier_id: &str,
) -> Option<&'a AffixGroupOption> {
    groups
        .iter()
        .find(|group| group.tiers.iter().any(|tier| tier.id == tier_id))
}

/// The tier IDs of `group` from the lowest level, as upstream orders them.
fn tier_ids(group: &AffixGroupOption) -> Vec<&str> {
    group
        .tiers
        .iter()
        .rev()
        .map(|tier| tier.id.as_str())
        .collect()
}

/// The entry of the drop-down: the lines, with `#` for each value when the group has tiers.
#[must_use]
pub fn group_label(group: &AffixGroupOption) -> String {
    let lines = group
        .tiers
        .first()
        .map_or_else(String::new, |tier| tier.lines.join("/"));
    if group.tiers.len() <= 1 {
        return lines;
    }
    replace_numbers(&replace_ranges(&lines))
}

/// Whether the "Roll:" slider shows: the group has tiers or a value range.
#[must_use]
pub fn has_roll(group: &AffixGroupOption) -> bool {
    group.tiers.len() > 1
        || group
            .tiers
            .iter()
            .any(|tier| tier.lines.iter().any(|line| find_range(line, 0).is_some()))
}

/// The slider position, from 0 to 1, of tier `tier_id` with roll `range`.
#[must_use]
pub fn roll_position(group: &AffixGroupOption, tier_id: &str, range: f64) -> f64 {
    let ids = tier_ids(group);
    let index = ids.iter().position(|id| *id == tier_id).unwrap_or(0);
    let count = f64::from(u32::try_from(ids.len()).unwrap_or(u32::MAX).max(1));
    let at = f64::from(u32::try_from(index).unwrap_or(u32::MAX));
    if range == 0.0 && index > 0 {
        return (at + LOWEST_ROLL) / count;
    }
    (at + range) / count
}

/// The tier and the roll at slider position `position` (upstream `SliderControl:GetDivVal`).
#[must_use]
pub fn tier_at_roll(group: &AffixGroupOption, position: f64) -> (String, f64) {
    let ids = tier_ids(group);
    let scaled = position * f64::from(u32::try_from(ids.len()).unwrap_or(u32::MAX));
    let index = scaled.ceil().max(1.0);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the index is at least 1 and at most the tier count"
    )]
    let tier = ids.get(index as usize - 1).copied().unwrap_or_default();
    (tier.to_owned(), scaled - index + 1.0)
}

/// The "Roll:" slider position of `slot`, from 0 to [`ROLL_STEPS`]: its tier and its first roll.
#[must_use]
pub fn slot_position(slot: &ItemAffixSlot, group: Option<&AffixGroupOption>) -> f64 {
    let first = slot.ranges.first().copied().unwrap_or(DEFAULT_ROLL);
    match (group, &slot.affix_id) {
        (Some(group), Some(id)) => (roll_position(group, id, first) * ROLL_STEPS).round(),
        _ => DEFAULT_ROLL * ROLL_STEPS,
    }
}

/// Slot `index` with the affix of `group` at slider position `position`, or empty. `rolls` are
/// the rolls of the slot that the "Roll:" slider keeps, and empty for a new affix, which has one
/// roll for all of its values. A tier with more rolls fills the missing ones as upstream
/// `fillAffixRanges`: from a single roll, else with the default roll.
#[must_use]
pub fn slot_patch(
    index: usize,
    group: Option<&AffixGroupOption>,
    position: f64,
    rolls: &[f64],
) -> AffixSlotPatch {
    let Some(group) = group else {
        return AffixSlotPatch {
            slot: index,
            affix_id: None,
            ranges: vec![DEFAULT_ROLL],
        };
    };
    let (affix_id, range) = tier_at_roll(group, position / ROLL_STEPS);
    let count = group
        .tiers
        .iter()
        .find(|tier| tier.id == affix_id)
        .map_or(1, |tier| tier.rolls);
    let later = (1..count).map(|roll| match rolls {
        [single] => *single,
        _ => rolls.get(roll).copied().unwrap_or(DEFAULT_ROLL),
    });
    AffixSlotPatch {
        slot: index,
        affix_id: Some(affix_id),
        ranges: if rolls.is_empty() {
            vec![range]
        } else {
            std::iter::once(range).chain(later).collect()
        },
    }
}

/// The "Roll 2:" to "Roll 4:" slider positions of `slot`, from 0 to [`ROLL_STEPS`]: one for each
/// roll after the first when its values roll separately.
#[must_use]
pub fn later_roll_positions(slot: &ItemAffixSlot) -> Vec<f64> {
    if slot.affix_id.is_none() {
        return Vec::new();
    }
    slot.ranges
        .iter()
        .skip(1)
        .take(MAX_ROLLS - 1)
        .map(|range| (range * ROLL_STEPS).round())
        .collect()
}

/// `slot` with roll `roll` (from 0) at slider position `position`.
#[must_use]
pub fn roll_patch(
    index: usize,
    slot: &ItemAffixSlot,
    roll: usize,
    position: f64,
) -> AffixSlotPatch {
    let mut ranges = slot.ranges.clone();
    if let Some(range) = ranges.get_mut(roll) {
        *range = position / ROLL_STEPS;
    }
    AffixSlotPatch {
        slot: index,
        affix_id: slot.affix_id.clone(),
        ranges,
    }
}

/// The group of the affix of each slot.
#[must_use]
pub fn selected_groups<'a>(
    slots: &[ItemAffixSlot],
    groups: &'a [AffixGroupOption],
) -> Vec<Option<&'a AffixGroupOption>> {
    slots
        .iter()
        .map(|slot| group_of_tier(groups, slot.affix_id.as_deref()?))
        .collect()
}

/// The groups of `groups` that slot `index` offers: its own one, and each one that is not in
/// another slot and shares no family with the group of another slot. `selected` has the group of
/// each slot.
#[must_use]
pub fn offered_groups<'a>(
    groups: &'a [AffixGroupOption],
    selected: &[Option<&AffixGroupOption>],
    index: usize,
) -> Vec<&'a AffixGroupOption> {
    let current = selected.get(index).copied().flatten();
    let others: Vec<&AffixGroupOption> = selected
        .iter()
        .enumerate()
        .filter(|(other, _)| *other != index)
        .filter_map(|(_, group)| *group)
        .collect();
    groups
        .iter()
        .filter(|group| {
            Some(*group) == current
                || !others.iter().any(|other| {
                    group_key(group) == group_key(other)
                        || families_overlap(&group.families, &other.families)
                })
        })
        .collect()
}

/// The number of `slots[index]` among the slots of its type, from 1.
#[must_use]
pub fn slot_number(slots: &[ItemAffixSlot], index: usize) -> usize {
    let Some(affix_type) = slots.get(index).map(|slot| slot.affix_type) else {
        return 0;
    };
    slots
        .iter()
        .take(index + 1)
        .filter(|slot| slot.affix_type == affix_type)
        .count()
}

/// The tier that stands for a group in the sort: the middle one, as upstream
/// `pickModifierFromList`.
#[must_use]
pub fn middle_tier_id(group: &AffixGroupOption) -> Option<&str> {
    let last = group.tiers.len().checked_sub(1)?;
    // Tiers come highest level first; upstream counts from the lowest.
    let middle = last - last.div_ceil(2);
    group.tiers.get(middle).map(|tier| tier.id.as_str())
}

/// The end of a value range such as `(10-20)` or `(-5--1)` that starts at byte `start` of `text`.
fn find_range(text: &str, start: usize) -> Option<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut from = start;
    while let Some(offset) = text.get(from..)?.find('(') {
        let open = from + offset;
        if let Some(end) = range_end(bytes, open) {
            return Some((open, end));
        }
        from = open + 1;
    }
    None
}

/// The end of the range `(` `-`? number `-` `-`? number `)` that opens at `open`, if any.
fn range_end(bytes: &[u8], open: usize) -> Option<usize> {
    let mut at = open + 1;
    at = number_run(bytes, at)?;
    if bytes.get(at) != Some(&b'-') {
        return None;
    }
    at = number_run(bytes, at + 1)?;
    (bytes.get(at) == Some(&b')')).then_some(at + 1)
}

/// The end of an optional `-` and one or more digits or dots from `at`.
fn number_run(bytes: &[u8], at: usize) -> Option<usize> {
    let start = if bytes.get(at) == Some(&b'-') {
        at + 1
    } else {
        at
    };
    let end = start
        + bytes
            .get(start..)?
            .iter()
            .take_while(|b| b.is_ascii_digit() || **b == b'.')
            .count();
    (end > start).then_some(end)
}

/// `text` with each value range replaced by `#`.
fn replace_ranges(text: &str) -> String {
    let mut out = String::new();
    let mut from = 0;
    while let Some((open, end)) = find_range(text, from) {
        out.push_str(&text[from..open]);
        out.push('#');
        from = end;
    }
    out.push_str(&text[from..]);
    out
}

/// The end of a number (`-`? digits, `.`?, digits) that starts at byte `at` of `bytes`, if any.
fn number_end(bytes: &[u8], at: usize) -> Option<usize> {
    let digits_from = if bytes.get(at) == Some(&b'-') {
        at + 1
    } else {
        at
    };
    let digits = |from: usize| {
        from + bytes.get(from..).map_or(0, |rest| {
            rest.iter().take_while(|b| b.is_ascii_digit()).count()
        })
    };
    let end = digits(digits_from);
    if end == digits_from {
        return None;
    }
    Some(if bytes.get(end) == Some(&b'.') {
        digits(end + 1)
    } else {
        end
    })
}

/// `text` with each number (`-`? digits, `.`?, digits) replaced by `#`.
fn replace_numbers(text: &str) -> String {
    let mut out = String::new();
    let mut at = 0;
    while let Some(c) = text[at..].chars().next() {
        if let Some(end) = number_end(text.as_bytes(), at) {
            out.push('#');
            at = end;
        } else {
            out.push(c);
            at += c.len_utf8();
        }
    }
    out
}
