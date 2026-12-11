//! Socket groups of the skills that items and passives grant (`CalcSetup.lua:1890-2140`).

mod item_skills;
#[cfg(test)]
mod tests;
mod thorns;
mod tree;
#[cfg(test)]
mod tree_tests;

use pob_core::FullDpsSkillRow;
use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup, SkillWeaponSets};
use pob_core::mod_db::{EvalConfig, ModStore};
use pob_data_gen::game_data::GameDataBundle;

use self::item_skills::{ItemSkill, default_attacks, item_skills};
pub(in crate::calc) use self::thorns::without_unused_thorns;
pub(in crate::calc) use self::tree::with_tree_groups;
use super::granted_effects::active_skills;
use super::{gem_skill, granted_skill_level};
use crate::calc::output::GroupSpiritReservation;
use crate::calc::setup::weapon_sets::DEFAULT_ATTACK_SOURCE;
use crate::calc::setup::{Env, gem_stat_requirement};

/// A build with the socket groups of the skills that its items grant.
pub(in crate::calc) struct ItemGroups {
    pub(in crate::calc) doc: BuildDocument,
    /// Index that each group has in the original build. `None` for a new group.
    original_indices: Vec<Option<usize>>,
    /// Index of each group of the original build. `None` for a removed group.
    group_indices: Vec<Option<usize>>,
    set_index: usize,
    /// Whether an item grants the skill of each group.
    granted: Vec<bool>,
}

impl ItemGroups {
    fn new(doc: &BuildDocument, set_index: usize) -> Self {
        let count = doc.skill_sets[set_index].groups.len();
        Self {
            doc: doc.clone(),
            original_indices: (0..count).map(Some).collect(),
            group_indices: (0..count).map(Some).collect(),
            set_index,
            granted: vec![false; count],
        }
    }

    /// Returns the index of a group of the original build and whether it merged into another
    /// group. `None` for a group that no item grants any longer.
    pub(in crate::calc) fn map_group_index(&self, original_index: usize) -> Option<(usize, bool)> {
        let index = self.group_indices[original_index]?;
        Some((index, self.original_indices[index] != Some(original_index)))
    }

    /// Gives the rows the group indices of the original build, without the rows of new groups.
    pub(in crate::calc) fn align_full_dps_rows(&self, rows: &mut Vec<FullDpsSkillRow>) {
        rows.retain_mut(|row| {
            let Some(&Some(original)) = self.original_indices.get(row.group_index) else {
                return false;
            };
            row.group_index = original;
            true
        });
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
        for (mut entry, original_index) in reservations.drain(..).zip(&self.original_indices) {
            if let Some(original_index) = *original_index {
                entry.group_index = original_index;
                aligned[original_index] = entry;
            }
        }
        *reservations = aligned;
    }

    fn groups(&self) -> &[SkillGroup] {
        &self.doc.skill_sets[self.set_index].groups
    }

    fn groups_mut(&mut self) -> &mut Vec<SkillGroup> {
        &mut self.doc.skill_sets[self.set_index].groups
    }

    /// Adds the group of `skill`, or updates the group that the build has for it.
    fn grant(&mut self, skill: &ItemSkill<'_>) {
        let index = match (self.group_of(skill), self.legacy_group_of(skill)) {
            (Some(own), Some(legacy)) => {
                self.merge(own, legacy);
                legacy - usize::from(own < legacy)
            }
            (Some(index), None) | (None, Some(index)) => index,
            (None, None) if skill.is_default_attack() => return,
            (None, None) => {
                self.groups_mut().push(SkillGroup {
                    enabled: true,
                    main_active_skill: 1,
                    ..SkillGroup::default()
                });
                self.original_indices.push(None);
                self.granted.push(false);
                self.groups().len() - 1
            }
        };
        self.granted[index] = true;
        skill.update(&mut self.groups_mut()[index]);
    }

    /// Index of the group that the build has for `skill`. An item can grant a skill twice.
    fn group_of(&self, skill: &ItemSkill<'_>) -> Option<usize> {
        let groups = || {
            self.groups()
                .iter()
                .enumerate()
                .filter_map(|(index, group)| {
                    (skill.is_source_of(group)
                        && group.slot.as_deref() == Some(skill.slot)
                        && skill.is_first_gem_of(group))
                    .then_some(index)
                })
        };
        groups()
            .find(|&index| !self.granted[index])
            .or_else(|| groups().next())
    }

    /// Index of the plain group whose first gem is `skill` at the same level, or at the
    /// normalized level when the exact level does not match.
    fn legacy_group_of(&self, skill: &ItemSkill<'_>) -> Option<usize> {
        let highest = skill.skill.levels.iter().map(|l| l.level).max();
        let normalized =
            highest.map_or(skill.level, |highest| skill.level.clamp(1, highest.max(1)));
        (0..self.groups().len()).find(|&index| {
            let group = &self.groups()[index];
            let level = group.gems.first().and_then(|gem| gem.level);
            let matches = if skill.is_default_attack() {
                let sets = group.weapon_sets;
                sets == SkillWeaponSets::Both || sets == skill.weapon_sets()
            } else {
                level == Some(skill.level) || level == Some(normalized)
            };
            group.source.is_none()
                && !self.granted[index]
                && skill.is_first_gem_of(group)
                && matches
        })
    }

    /// Merges the granted group at `granted_index` into the plain group at `legacy_index`. The
    /// plain group becomes the main group when the granted group was the main group.
    fn merge(&mut self, granted_index: usize, legacy_index: usize) {
        let granted = self.groups()[granted_index].clone();
        for extra in granted.gems.iter().skip(1) {
            add_gem(&mut self.groups_mut()[legacy_index], extra);
        }
        self.remove(granted_index, Some(legacy_index));
    }

    /// Removes the group at `index`. Its index in the build becomes the one of the group at
    /// `merged_into`.
    fn remove(&mut self, index: usize, merged_into: Option<usize>) {
        let shifted = |other: usize| other - usize::from(other > index);
        let remap = |other: usize| {
            if other == index {
                merged_into.map(shifted)
            } else {
                Some(shifted(other))
            }
        };
        self.groups_mut().remove(index);
        self.original_indices.remove(index);
        self.granted.remove(index);
        for mapped in &mut self.group_indices {
            *mapped = mapped.and_then(remap);
        }
        // The number of the main group stays when that group is removed.
        if let Some(main) = main_group_index(&self.doc).and_then(remap) {
            self.doc.meta.main_socket_group = u32::try_from(main + 1).unwrap_or(1);
        }
    }

    /// Removes the groups of items that no longer grant their skill.
    fn remove_stale(&mut self) {
        for index in (0..self.groups().len()).rev() {
            if is_item_group(&self.groups()[index]) && !self.granted[index] {
                self.remove(index, None);
            }
        }
    }
}

impl ItemSkill<'_> {
    fn is_first_gem_of(&self, group: &SkillGroup) -> bool {
        let first = group.gems.first().and_then(|gem| gem.skill_id.as_deref());
        first == Some(self.skill.id.as_str())
    }

    fn is_source_of(&self, group: &SkillGroup) -> bool {
        let source = group.source.as_deref();
        source.is_some_and(|source| source.starts_with(&self.source))
    }

    /// The weapon set of the slot of the skill.
    fn weapon_sets(&self) -> SkillWeaponSets {
        if self.slot.ends_with("Swap") {
            SkillWeaponSets::Set2
        } else {
            SkillWeaponSets::Set1
        }
    }

    /// Makes the skill the first gem of `group`.
    fn update(&self, group: &mut SkillGroup) {
        if !self.is_source_of(group) {
            group.source = Some(self.source.clone());
        }
        group.slot = Some(self.slot.to_owned());
        grant_first_gem(group, &self.skill.id, &self.skill.name, self.level);
        if !self.supports {
            group.gems.truncate(1);
        }
    }
}

/// Whether an item or the default attack of a weapon adds `group`.
fn is_item_group(group: &SkillGroup) -> bool {
    group
        .source
        .as_deref()
        .is_some_and(|source| source.starts_with("Item:") || source == DEFAULT_ATTACK_SOURCE)
}

/// Makes the skill `skill_id` the first gem of `group`, with the settings of a granted skill.
fn grant_first_gem(group: &mut SkillGroup, skill_id: &str, name: &str, level: u32) {
    if group.gems.is_empty() {
        group.gems.push(GemSpec {
            name_spec: name.to_owned(),
            ..GemSpec::default()
        });
    }
    let gem = &mut group.gems[0];
    gem.skill_id = Some(skill_id.to_owned());
    gem.level = Some(level);
    gem.quality = Some(0);
    gem.enabled = true;
    gem.count = 1;
    gem.corrupted = false;
    gem.corrupt_level = 0;
    gem.enable_global1 = true;
    gem.enable_global2 = true;
}

/// Adds `gem` to `group` if the group does not have it.
fn add_gem(group: &mut SkillGroup, gem: &GemSpec) {
    if !group.gems.iter().any(|other| same_granted_gem(other, gem)) {
        group.gems.push(gem.clone());
    }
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

/// Returns `doc` with one socket group for each skill that an item grants, and without the groups
/// of items that grant no skill. A plain group that holds the same skill and level takes over the
/// item slot, as upstream does for a build that is older than the granted groups. It keeps its own
/// settings, such as its main active skill (`CalcSetup.lua:1904-2025`, `:2110-2135`).
///
/// Returns `None` when no group changes.
pub(in crate::calc) fn with_item_groups(
    doc: &BuildDocument,
    data: &GameDataBundle,
) -> Option<ItemGroups> {
    let set_index = active_set_index(doc)?;
    let groups = &doc.skill_sets[set_index].groups;
    let mut skills = item_skills(doc, data);
    // A build without a group for a default attack behaves the same.
    skills.extend(
        default_attacks(doc, data)
            .into_iter()
            .filter(|attack| groups.iter().any(|group| attack.is_first_gem_of(group))),
    );
    if skills.is_empty() && !groups.iter().any(is_item_group) {
        return None;
    }
    let mut result = ItemGroups::new(doc, set_index);
    for skill in &skills {
        result.grant(skill);
    }
    result.remove_stale();
    (result.groups() != groups).then_some(result)
}

/// Returns `doc` where the level of the skills of items is one whose level and attribute
/// requirements the player meets (`CalcSetup.lua:2220-2231`). `None` when no level changes.
pub(in crate::calc) fn with_usable_item_levels(
    doc: &BuildDocument,
    env: &Env<'_>,
    data: &GameDataBundle,
) -> Option<BuildDocument> {
    let mut result: Option<BuildDocument> = None;
    let set_index = active_set_index(doc)?;
    for (index, group) in doc.skill_sets[set_index].groups.iter().enumerate() {
        let (Some(source), Some(gem)) = (&group.source, group.gems.first()) else {
            continue;
        };
        let (true, Some(skill), Some(def)) = (
            source.starts_with("Item:"),
            gem_skill(data, gem),
            super::gem_def(data, gem),
        ) else {
            continue;
        };
        let env = env.of_group(doc, group);
        let attributes = ["Str", "Dex", "Int"].map(|name| {
            env.db
                .combine(&[name], &EvalConfig::default())
                .round()
                .max(0.0)
        });
        let weights = [def.req_str, def.req_dex, def.req_int];
        let level = granted_skill_level(skill, gem.level.unwrap_or(1), |requirement| {
            requirement <= env.level
                && attributes.iter().zip(weights).all(|(attribute, weight)| {
                    gem_stat_requirement(requirement, weight, false) <= *attribute
                })
        });
        if gem.level != Some(level) {
            let doc = result.get_or_insert_with(|| doc.clone());
            doc.skill_sets[set_index].groups[index].gems[0].level = Some(level);
        }
    }
    result
}

/// Whether `existing` is the same gem as `gem` (`socketGroupHasGem`, `CalcSetup.lua:774-783`).
fn same_granted_gem(existing: &GemSpec, gem: &GemSpec) -> bool {
    (gem.gem_id.is_some() && existing.gem_id == gem.gem_id)
        || (gem.skill_id.is_some() && existing.skill_id == gem.skill_id)
        || (gem.gem_id.is_none() && gem.skill_id.is_none() && existing.name_spec == gem.name_spec)
}

/// Gem index and id of the active skill that `group.main_active_skill` selects, matching the
/// `find_main_skill` clamping.
fn selected_active_skill<'a>(
    group: &'a SkillGroup,
    data: &'a GameDataBundle,
) -> Option<(usize, &'a str)> {
    let actives: Vec<(usize, &str)> = active_skills(&group.gems, data)
        .map(|(index, main)| (index, main.skill.id.as_str()))
        .collect();
    let pick = usize::try_from(group.main_active_skill)
        .ok()
        .unwrap_or(1)
        .saturating_sub(1)
        .min(actives.len().checked_sub(1)?);
    Some(actives[pick])
}

/// 1-based position of the active skill that the gem at `gem_index` grants.
fn active_skill_position(
    group: &SkillGroup,
    (gem_index, skill_id): (usize, &str),
    data: &GameDataBundle,
) -> Option<u32> {
    let position = active_skills(&group.gems, data)
        .position(|(index, main)| index == gem_index && main.skill.id == skill_id)?;
    u32::try_from(position + 1).ok()
}

/// Selects the active skill `skill_id` of the gem of `granted` at `selected_index` in the merged
/// group `legacy`. Returns the index of that gem in `legacy`.
fn preserve_granted_selection(
    legacy: &mut SkillGroup,
    granted: &SkillGroup,
    (selected_index, skill_id): (usize, &str),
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
    if let Some(position) = active_skill_position(legacy, (dest_index, skill_id), data) {
        legacy.main_active_skill = position;
    }
    Some(dest_index)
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
    let Some(adopted) = with_item_groups(doc, data) else {
        return;
    };
    let Some((merged_index, true)) = (target < adopted.group_indices.len())
        .then(|| adopted.map_group_index(target))
        .flatten()
    else {
        return;
    };
    let Some(legacy_index) = adopted.original_indices[merged_index] else {
        return;
    };
    let granted = &doc.skill_sets[set_index].groups[target];
    let mut merged = adopted.doc.skill_sets[set_index].groups[merged_index].clone();
    let Some(dest_index) = selected_active_skill(granted, data)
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
