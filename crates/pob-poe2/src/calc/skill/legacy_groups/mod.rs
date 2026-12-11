//! Adoption of socket groups that predate item-granted skill groups (`CalcSetup.lua:1880-1960`).

#[cfg(test)]
mod tests;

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
    pub(in crate::calc) fn map_group_index(&self, original_index: usize) -> (usize, bool) {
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

/// The plain group that the calculation uses in place of an item-granted group.
pub struct AdoptingGroup {
    /// Index of the plain group in the active skill set.
    pub index: usize,
    /// The plain group with the gems of the granted group.
    pub group: SkillGroup,
    /// Where the build has each gem of `group`, as the index of its group and its index there.
    pub gems: Vec<(usize, usize)>,
    /// The same for the gem of `group` that stands for each gem of the granted group.
    pub granted_gems: Vec<(usize, usize)>,
}

/// The plain group that adopts the item-granted group at `granted_index` of the active skill set.
#[must_use]
pub fn adopting_group(
    doc: &BuildDocument,
    data: &GameDataBundle,
    granted_index: usize,
) -> Option<AdoptingGroup> {
    let set_index = active_set_index(doc)?;
    let groups = &doc.skill_sets[set_index].groups;
    let granted = groups.get(granted_index)?;
    let adopted = with_adopted_legacy_groups(doc, data)?;
    let (merged_index, true) = adopted.map_group_index(granted_index) else {
        return None;
    };
    let index = adopted.original_indices[merged_index];
    let group = adopted.doc.skill_sets[set_index].groups[merged_index].clone();
    let own_count = groups[index].gems.len();
    let gems: Vec<_> = (0..group.gems.len())
        .map(|gem| {
            if gem < own_count {
                return Some((index, gem));
            }
            // The merge appends copies of the gems of the granted group.
            let source = granted.gems.iter().position(|g| *g == group.gems[gem])?;
            Some((granted_index, source))
        })
        .collect::<Option<_>>()?;
    let stand_in = |(position, gem): (usize, &GemSpec)| {
        if position == 0 {
            gems.first().copied()
        } else {
            let same = group.gems.iter().position(|g| same_granted_gem(g, gem))?;
            Some(gems[same])
        }
    };
    let granted_gems = granted.gems.iter().enumerate().map(stand_in);
    let granted_gems = granted_gems.collect::<Option<_>>()?;
    Some(AdoptingGroup {
        index,
        group,
        gems,
        granted_gems,
    })
}
