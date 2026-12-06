//! Adoption of socket groups that predate item-granted skill groups (`CalcSetup.lua:1880-1960`).

use pob_core::FullDpsSkillRow;
use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup};
use pob_data_gen::game_data::GameDataBundle;

use crate::calc::output::GroupSpiritReservation;

pub(in crate::calc) struct AdoptedLegacyGroups {
    pub(in crate::calc) doc: BuildDocument,
    original_indices: Vec<usize>,
    group_indices: Vec<usize>,
}

impl AdoptedLegacyGroups {
    /// Returns the resulting index and whether this group merged into another group.
    pub(super) fn map_group_index(&self, original_index: usize) -> (usize, bool) {
        let index = self.group_indices[original_index];
        (index, self.original_indices[index] != original_index)
    }

    pub(in crate::calc) fn align_full_dps_rows(&self, rows: &mut [FullDpsSkillRow]) {
        for row in rows {
            if let Some(&original) = self.original_indices.get(row.group_index) {
                row.group_index = original;
            }
        }
    }

    pub(in crate::calc) fn align_reservations(
        &self,
        reservations: &mut Vec<GroupSpiritReservation>,
    ) {
        // A granted group that merged into an adopted legacy group keeps an inactive zero row.
        // The row of the adopted group holds the reservation.
        let mut aligned: Vec<_> = (0..self.group_indices.len())
            .map(|group_index| GroupSpiritReservation {
                group_index,
                ..GroupSpiritReservation::default()
            })
            .collect();
        for (mut entry, &original_index) in reservations.drain(..).zip(&self.original_indices) {
            entry.group_index = original_index;
            aligned[original_index] = entry;
        }
        *reservations = aligned;
    }

    fn merge_groups(&mut self, set_index: usize, granted_index: usize, legacy_index: usize) {
        let remap = |index| {
            let index = if index == granted_index {
                legacy_index
            } else {
                index
            };
            index - usize::from(index > granted_index)
        };
        let main = main_group_index(&self.doc);
        let groups = &mut self.doc.skill_sets[set_index].groups;
        let granted = groups.remove(granted_index);
        merge_granted_group(&mut groups[remap(legacy_index)], &granted);
        self.original_indices.remove(granted_index);
        for index in &mut self.group_indices {
            *index = remap(*index);
        }
        if let Some(main) = main {
            self.doc.meta.main_socket_group = u32::try_from(remap(main) + 1).unwrap_or(1);
        }
    }
}

/// Level of the granted skill after it is limited to the levels that the skill defines
/// (`getNormalizedSkillLevel`, `CalcSetup.lua:667-676`).
fn normalized_level(data: &GameDataBundle, skill_id: &str, level: u32) -> u32 {
    data.skill_by_id(skill_id)
        .and_then(|skill| skill.levels.iter().map(|l| l.level).max())
        .map_or(level, |highest| level.clamp(1, highest.max(1)))
}

/// Finds the plain group whose first gem is the skill that `granted` provides at the same level,
/// or at the normalized level when the exact level does not match.
fn find_legacy_group(
    groups: &[SkillGroup],
    granted: &SkillGroup,
    data: &GameDataBundle,
) -> Option<usize> {
    let gem = granted.gems.first()?;
    let skill_id = gem.skill_id.as_ref()?;
    let normalized = gem
        .level
        .map(|level| normalized_level(data, skill_id, level));
    groups.iter().position(|group| {
        group.source.is_none()
            && group.gems.first().is_some_and(|first| {
                first.skill_id.as_ref() == Some(skill_id)
                    && (first.level == gem.level || first.level == normalized)
            })
    })
}

fn main_group_index(doc: &BuildDocument) -> Option<usize> {
    usize::try_from(doc.meta.main_socket_group)
        .ok()
        .and_then(|main| main.checked_sub(1))
}

fn active_set_index(doc: &BuildDocument) -> Option<usize> {
    doc.skill_sets
        .iter()
        .position(|set| set.id == doc.active_skill_set)
        .or_else(|| (!doc.skill_sets.is_empty()).then_some(0))
}

/// Lets a plain group that holds the same skill and level as an item-granted group take over the
/// item slot of that group, as upstream does when it generates the granted groups. The
/// duplicate granted group is removed, its extra gems move to the adopted group, and the adopted
/// group becomes the main group when the granted group was the main group
/// (`CalcSetup.lua:1904-1909`, `:2081-2101`). The adopted group keeps its own settings, such as
/// its main active skill. The main group keeps pointing at the same group when a removed group
/// precedes it.
///
/// Returns `None` when no group changes.
pub(in crate::calc) fn with_adopted_legacy_groups(
    doc: &BuildDocument,
    data: &GameDataBundle,
) -> Option<AdoptedLegacyGroups> {
    let mut result: Option<AdoptedLegacyGroups> = None;
    let set_index = active_set_index(doc)?;
    let mut granted_index = 0;
    let original_group_count = doc.skill_sets[set_index].groups.len();
    loop {
        let current = result.as_ref().map_or(doc, |adopted| &adopted.doc);
        let groups = &current.skill_sets[set_index].groups;
        let Some(granted) = groups.get(granted_index) else {
            break;
        };
        let original_index = result.as_ref().map_or(granted_index, |adopted| {
            adopted.original_indices[granted_index]
        });
        let original = &doc.skill_sets[set_index].groups[original_index];
        let is_item_group = original.slot.is_some()
            && original
                .source
                .as_deref()
                .is_some_and(|source| source.starts_with("Item:"));
        let Some(legacy_index) = is_item_group
            .then(|| find_legacy_group(groups, granted, data))
            .flatten()
        else {
            granted_index += 1;
            continue;
        };
        let target = result.get_or_insert_with(|| AdoptedLegacyGroups {
            doc: doc.clone(),
            original_indices: (0..original_group_count).collect(),
            group_indices: (0..original_group_count).collect(),
        });
        target.merge_groups(set_index, granted_index, legacy_index);
    }
    result
}

/// Whether `existing` is the same gem as `gem` (`socketGroupHasGem`, `CalcSetup.lua:774-783`).
fn same_granted_gem(existing: &GemSpec, gem: &GemSpec) -> bool {
    (gem.gem_id.is_some() && existing.gem_id == gem.gem_id)
        || (gem.skill_id.is_some() && existing.skill_id == gem.skill_id)
        || (gem.gem_id.is_none() && gem.skill_id.is_none() && existing.name_spec == gem.name_spec)
}

fn is_enabled_active_gem(gem: &GemSpec, data: &GameDataBundle) -> bool {
    gem.enabled && super::gem_skill(data, gem).is_some_and(|skill| !skill.is_support)
}

/// Gem index selected by `group.main_active_skill`, matching `find_main_skill` clamping.
fn selected_active_gem_index(group: &SkillGroup, data: &GameDataBundle) -> Option<usize> {
    let active_indices: Vec<usize> = group
        .gems
        .iter()
        .enumerate()
        .filter_map(|(index, gem)| is_enabled_active_gem(gem, data).then_some(index))
        .collect();
    if active_indices.is_empty() {
        return None;
    }
    let pick = usize::try_from(group.main_active_skill)
        .ok()
        .unwrap_or(1)
        .saturating_sub(1)
        .min(active_indices.len() - 1);
    Some(active_indices[pick])
}

/// 1-based active-skill position of `gem_index` in `group`.
fn active_skill_position(
    group: &SkillGroup,
    gem_index: usize,
    data: &GameDataBundle,
) -> Option<u32> {
    let position = group
        .gems
        .iter()
        .enumerate()
        .filter(|(_, gem)| is_enabled_active_gem(gem, data))
        .position(|(index, _)| index == gem_index)?;
    u32::try_from(position + 1).ok()
}

/// Selects the gem of `granted` at `selected_index` in the merged group `legacy`. Returns the
/// index of that gem in `legacy`.
fn preserve_granted_selection(
    legacy: &mut SkillGroup,
    granted: &SkillGroup,
    selected_index: usize,
    data: &GameDataBundle,
) -> Option<usize> {
    let source_gem = granted.gems.get(selected_index)?;
    let dest_index = if selected_index == 0 {
        (!legacy.gems.is_empty()).then_some(0)
    } else {
        legacy
            .gems
            .iter()
            .position(|gem| same_granted_gem(gem, source_gem))
    }?;
    let dest_gem = &mut legacy.gems[dest_index];
    dest_gem.enabled = true;
    if source_gem.skill_part.is_some() {
        dest_gem.skill_part = source_gem.skill_part;
    }
    if let Some(position) = active_skill_position(legacy, dest_index, data) {
        legacy.main_active_skill = position;
    }
    Some(dest_index)
}

/// Gives the plain group the item slot, the extra gems, and the active gem settings of the
/// granted group.
fn merge_granted_group(legacy: &mut SkillGroup, granted: &SkillGroup) {
    legacy.source.clone_from(&granted.source);
    legacy.slot.clone_from(&granted.slot);
    for extra in granted.gems.iter().skip(1) {
        if !legacy.gems.iter().any(|gem| same_granted_gem(gem, extra)) {
            legacy.gems.push(extra.clone());
        }
    }
    if let (Some(first), Some(source_gem)) = (legacy.gems.first_mut(), granted.gems.first()) {
        first.level = source_gem.level;
        first.quality = Some(0);
        first.enabled = true;
        first.count = 1;
        first.corrupted = false;
        first.corrupt_level = 0;
        first.enable_global1 = true;
        first.enable_global2 = true;
    }
}

/// Moves a Calcs target on an item-granted main group that a plain group adopts to the plain
/// group: the plain group selects the active skill and skill part that the target set on the
/// granted group. Upstream lists only the adopted group, so the target selects it there. A
/// calculation without a target keeps the settings of the adopted group
/// (`CalcSetup.lua:1905-1912`).
pub fn apply_adopted_group_target(doc: &mut BuildDocument, data: &GameDataBundle) {
    let (Some(set_index), Some(target)) = (active_set_index(doc), main_group_index(doc)) else {
        return;
    };
    let Some(adopted) = with_adopted_legacy_groups(doc, data) else {
        return;
    };
    let Some((merged_index, true)) =
        (target < adopted.group_indices.len()).then(|| adopted.map_group_index(target))
    else {
        return;
    };
    let legacy_index = adopted.original_indices[merged_index];
    let granted = &doc.skill_sets[set_index].groups[target];
    let mut merged = adopted.doc.skill_sets[set_index].groups[merged_index].clone();
    let Some(dest_index) = selected_active_gem_index(granted, data)
        .and_then(|selected| preserve_granted_selection(&mut merged, granted, selected, data))
    else {
        return;
    };
    let legacy = &mut doc.skill_sets[set_index].groups[legacy_index];
    legacy.main_active_skill = merged.main_active_skill;
    // A gem that the merge appends comes from the granted group, which already has the target.
    if let (Some(gem), Some(selected)) =
        (legacy.gems.get_mut(dest_index), merged.gems.get(dest_index))
    {
        gem.enabled = selected.enabled;
        gem.skill_part = selected.skill_part;
    }
}
