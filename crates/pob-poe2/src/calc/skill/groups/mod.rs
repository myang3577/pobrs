//! Socket groups of the skills that items and passives grant (`CalcSetup.lua:1890-2140`).

mod build_groups;
#[cfg(test)]
mod equipment_grants_tests;
#[cfg(test)]
mod equipment_legacy_tests;
mod explode;
mod items;
mod list;
mod slot_supports;
#[cfg(test)]
mod slot_tests;
#[cfg(test)]
mod tests;
mod thorns;
mod tree;
#[cfg(test)]
mod tree_tests;

use pob_core::build_xml::{BuildDocument, GemSpec, SkillCount, SkillGroup};
use pob_core::mod_db::{EvalConfig, ModStore};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::{GameDataBundle, SkillDef, SkillOrigin};

pub use self::build_groups::with_granted_groups;
pub(in crate::calc) use self::build_groups::{
    with_changed_gems, with_granted_groups_of, with_main_group_in_list,
};
pub(in crate::calc) use self::explode::{MonsterExplosion, explode_sources};
use self::items::{ItemSkill, SlotItems, source_key};
pub(in crate::calc) use self::items::{
    apply_default_curse_stats, group_source_item_id, is_default_item_curse,
    resolve_byrnabas_storm_caster,
};
use self::list::GrantedGroups;
use self::slot_supports::SlotSupports;
pub(in crate::calc) use self::thorns::with_thorns;
pub(in crate::calc) use self::tree::{granted_skill, with_tree_groups};
use super::{gem_instance_stats, gem_skill, granted_skill_level};
use crate::calc::items::weapon_slot_set;
use crate::calc::setup::{Env, active_item_set, gem_stat_requirement};

/// A gem of level 1 and quality 0 with `skill`, which the groups that upstream adds have.
fn level_1_gem(skill: &SkillDef) -> GemSpec {
    GemSpec {
        skill_id: Some(skill.id.clone()),
        name_spec: skill.name.clone(),
        level: Some(1),
        quality: Some(0),
        enabled: true,
        count: SkillCount::ONE,
        ..GemSpec::default()
    }
}

impl GrantedGroups {
    /// Adds the group of `skill`, or updates the group that the build has for it. Returns the
    /// index of the group.
    fn grant(
        &mut self,
        skill: &ItemSkill<'_>,
        (active_weapon_set, set_count): (u32, u32),
        constants: &Poe2Constants,
    ) -> usize {
        let index = match (
            self.group_of(skill),
            self.legacy_group_of(skill, active_weapon_set, set_count),
        ) {
            (Some(own), Some(legacy)) => {
                if self.groups[legacy].source.is_some() && customized(&self.groups[own]) {
                    self.merge(legacy, own)
                } else {
                    self.merge(own, legacy)
                }
            }
            (Some(index), None) | (None, Some(index)) => index,
            (None, None) => {
                let index = self.push_group();
                self.groups[index].group_count = initial_minion_count(skill, constants);
                index
            }
        };
        self.granted[index] = true;
        skill.update(&mut self.groups[index]);
        index
    }

    /// Index of the group that the build has for `skill`. An item can grant a skill twice.
    fn group_of(&self, skill: &ItemSkill<'_>) -> Option<usize> {
        let groups = || {
            self.groups.iter().enumerate().filter_map(|(index, group)| {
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

    /// Index of the first group that upstream gives to `skill` instead of a group of its own: a
    /// group of the item that granted the skill in older builds, or a plain group whose first gem
    /// is `skill` at the same level, or at the normalized level when the exact level does not
    /// match. A gem that the user can socket is not the skill of the item. Upstream keeps the
    /// first group of the list that matches either way (`CalcSetup.lua:1956-1978`).
    fn legacy_group_of(
        &self,
        skill: &ItemSkill<'_>,
        active_weapon_set: u32,
        set_count: u32,
    ) -> Option<usize> {
        let of_legacy_grant = |group: &SkillGroup| {
            skill.legacy.as_ref().is_some_and(|legacy| {
                group.source.as_deref().is_some_and(|source| {
                    source_key(source) == source_key(&legacy.source)
                        && group.slot.as_deref() == Some(legacy.slot)
                        && (has_first_skill(group, legacy.skill_id)
                            || skill.is_default_attack() && skill.is_first_gem_of(group))
                })
            })
        };
        let plain_groups = skill.is_default_attack() || skill.skill.origin == SkillOrigin::Item;
        let highest = skill.skill.levels.iter().map(|l| l.level).max();
        let normalized =
            highest.map_or(skill.level, |highest| skill.level.clamp(1, highest.max(1)));
        let is_plain = |group: &SkillGroup| {
            let level = group.gems.first().and_then(|gem| gem.level);
            let matches = if skill.is_default_attack() {
                let sets = group.weapon_sets;
                sets.is_all_in(set_count)
                    || Some(sets.active_set(active_weapon_set)) == skill.weapon_set()
            } else {
                level == Some(skill.level) || level == Some(normalized)
            };
            plain_groups && group.source.is_none() && skill.is_first_gem_of(group) && matches
        };
        (0..self.groups.len()).find(|&index| {
            let group = &self.groups[index];
            !self.granted[index] && (of_legacy_grant(group) || is_plain(group))
        })
    }

    /// Gives each skill that an item grants a group, and each default attack of a weapon. A plain
    /// group that holds the same skill and level takes over the item slot, as upstream does for a
    /// build that is older than the granted groups. It keeps its own settings, such as its main
    /// active skill (`CalcSetup.lua:1904-2025`). `original` is the groups of the build.
    fn grant_item_skills(
        &mut self,
        doc: &BuildDocument,
        original: &[SkillGroup],
        (data, constants, parser): (
            &GameDataBundle,
            &Poe2Constants,
            &crate::mod_parser::ModParser,
        ),
        weapon_set_count: u32,
        has_flag: &dyn Fn(&str) -> bool,
    ) {
        let active_weapon_set = active_item_set(doc).map_or(1, |set| set.weapon_set);
        let items = SlotItems {
            doc,
            data,
            parser,
            weapon_set_count,
            has_flag,
        };
        let mut skills = items.granted_skills();
        skills.extend(items.default_attacks());
        let mut slot_supports = SlotSupports::of_groups(original, data);
        for skill in &skills {
            let index = self.grant(skill, (active_weapon_set, weapon_set_count), constants);
            if let Some(slot) = skill.support_slot() {
                slot_supports.add_to(slot, skill.supports, &mut self.groups[index]);
            }
        }
        slot_supports.clear_slots(self);
    }
}

/// The number of minions that a new group of `skill` starts with: the minions that reserve no
/// Spirit, up to the number that the skill asks for. A skill without these stats keeps the
/// default count (`CalcSetup.lua:2066-2073`).
fn initial_minion_count(skill: &ItemSkill<'_>, constants: &Poe2Constants) -> Option<SkillCount> {
    let def = skill.skill;
    if !def
        .skill_types
        .iter()
        .any(|kind| kind == "MultipleReservation")
    {
        return None;
    }
    let stats = gem_instance_stats(
        def,
        def.stat_sets.first()?,
        skill.level,
        0,
        false,
        constants,
    );
    let desired = stats.get("skill_desired_initial_amount")?;
    let free = stats.get("first_X_minions_have_0_base_spirit_reservation")?;
    SkillCount::new(desired.min(*free))
}

fn customized(group: &SkillGroup) -> bool {
    group.gems.len() > 1
        || group
            .label
            .as_ref()
            .is_some_and(|label| !label.trim().is_empty())
        || !group.enabled
        || group.include_in_full_dps
        || group.group_count.is_some()
        || group.main_active_skill != 1
        || group.main_active_skill_calcs != 1
}

/// Whether the first gem of `group` is the skill `skill_id`.
fn has_first_skill(group: &SkillGroup, skill_id: &str) -> bool {
    group.gems.first().and_then(|gem| gem.skill_id.as_deref()) == Some(skill_id)
}

impl ItemSkill<'_> {
    fn is_first_gem_of(&self, group: &SkillGroup) -> bool {
        has_first_skill(group, &self.skill.id)
    }

    fn is_source_of(&self, group: &SkillGroup) -> bool {
        let source = group.source.as_deref();
        source.is_some_and(|source| source_key(source) == source_key(&self.source))
    }

    /// The weapon set of the slot of the skill.
    fn weapon_set(&self) -> Option<u32> {
        weapon_slot_set(self.slot)
    }

    fn support_slot(&self) -> Option<&str> {
        if self.is_default_attack() {
            self.legacy.as_ref().map(|grant| grant.slot)
        } else {
            Some(self.slot)
        }
    }

    /// Makes the skill the first gem of `group`.
    fn update(&self, group: &mut SkillGroup) {
        if !self.is_source_of(group) {
            group.source = Some(self.source.clone());
        }
        group.slot = Some(self.slot.to_owned());
        grant_first_gem(
            group,
            (&self.skill.id, &self.skill.name),
            self.level,
            self.quality,
        );
        if !self.supports {
            group.gems.truncate(1);
        }
    }
}

/// Whether an item or the default attack of a weapon adds `group`.
#[cfg(test)]
fn is_item_group(group: &SkillGroup) -> bool {
    group.source.as_deref().is_some_and(|source| {
        source.starts_with("Item:")
            || source == crate::calc::setup::weapon_sets::DEFAULT_ATTACK_SOURCE
    })
}

/// Makes the skill `skill_id` the first gem of `group`, with the settings of a granted skill.
fn grant_first_gem(
    group: &mut SkillGroup,
    (skill_id, name): (&str, &str),
    level: u32,
    quality: u32,
) {
    if group.gems.is_empty() {
        group.gems.push(GemSpec {
            name_spec: name.to_owned(),
            ..GemSpec::default()
        });
    }
    let gem = &mut group.gems[0];
    gem.skill_id = Some(skill_id.to_owned());
    gem.level = Some(level);
    gem.quality = Some(quality);
    gem.enabled = true;
    gem.count = SkillCount::ONE;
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

fn active_set_index(doc: &BuildDocument) -> Option<usize> {
    doc.skill_sets
        .iter()
        .position(|set| set.id == doc.active_skill_set)
        .or_else(|| (!doc.skill_sets.is_empty()).then_some(0))
}

/// Returns `doc` with the groups of the skills that its items grant, and without the groups of
/// items that grant no skill. `has_flag` tells whether the passives set a flag. `None` when no
/// group changes.
#[cfg(test)]
pub(in crate::calc) fn with_item_groups(
    doc: &BuildDocument,
    data: &GameDataBundle,
    has_flag: impl Fn(&str) -> bool,
) -> Option<BuildDocument> {
    let set_index = active_set_index(doc)?;
    let constants = pob_fixtures::poe2_constants().ok()?;
    let weapon_set_count = constants.character.weapon_set_count(
        active_item_set(doc).is_some_and(|set| set.weapon_set == 3),
        has_flag("AdditionalWeaponSet"),
    );
    let parser = crate::mod_parser::ModParser::new(
        data,
        &pob_data_gen::tree::TreeNames::default(),
        &constants,
    );
    let mut list = GrantedGroups::new(doc, set_index);
    list.grant_item_skills(
        doc,
        &doc.skill_sets[set_index].groups,
        (data, &constants, &parser),
        weapon_set_count,
        &has_flag,
    );
    list.remove_unmarked(is_item_group);
    list.into_doc(doc, set_index)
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
