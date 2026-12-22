//! Constructors for the tags of the parser tables.

use pob_core::mod_db::{
    KeywordFlags, ModFlags, ModTag, MultiplierThresholdTag, SkillNameTag, SocketedInTag,
    StatThresholdTag,
};
pub(super) use pob_core::mod_parser::tags::{
    TagFields, actor_condition as actor_cond, enemy_condition as enemy_cond, global_limit,
    multipliers as mults, on_actor as actor, per_stat, per_stats, percent_stat,
};

use crate::calc::skill_type_id;

fn owned(names: &[&str]) -> Vec<String> {
    names.iter().map(|&name| name.to_owned()).collect()
}

/// One or more tags, in the order in which they apply.
pub(super) trait Tags {
    fn into_tags(self) -> Vec<ModTag>;
}

impl Tags for ModTag {
    fn into_tags(self) -> Vec<ModTag> {
        vec![self]
    }
}

impl<const N: usize> Tags for [ModTag; N] {
    fn into_tags(self) -> Vec<ModTag> {
        self.into()
    }
}

pub(super) fn cond(var: &str) -> ModTag {
    ModTag::condition(var)
}

pub(super) fn not_cond(var: &str) -> ModTag {
    ModTag::not_condition(var)
}

/// At least one of the conditions holds.
pub(super) fn any_cond(vars: &[&str]) -> ModTag {
    ModTag::ConditionList {
        var_list: owned(vars),
        neg: false,
    }
}

/// None of the conditions holds.
pub(super) fn no_cond(vars: &[&str]) -> ModTag {
    ModTag::ConditionList {
        var_list: owned(vars),
        neg: true,
    }
}

pub(super) fn not_enemy_cond(var: &str) -> ModTag {
    ModTag::ActorCondition {
        actor: Some("enemy".to_owned()),
        var: Some(var.to_owned()),
        neg: true,
    }
}

fn enemy_cond_list(vars: &[&str], neg: bool) -> ModTag {
    ModTag::ActorConditionList {
        actor: "enemy".to_owned(),
        var_list: owned(vars),
        neg,
    }
}

pub(super) fn any_enemy_cond(vars: &[&str]) -> ModTag {
    enemy_cond_list(vars, false)
}

pub(super) fn no_enemy_cond(vars: &[&str]) -> ModTag {
    enemy_cond_list(vars, true)
}

pub(super) fn mult(var: &str) -> ModTag {
    ModTag::multiplier(var)
}

fn stat_threshold(stat: &str, threshold: f64, upper: bool) -> ModTag {
    ModTag::StatThreshold(StatThresholdTag {
        stat: stat.to_owned(),
        threshold,
        upper,
        threshold_stat: None,
    })
}

pub(super) fn stat_at_least(stat: &str, threshold: f64) -> ModTag {
    stat_threshold(stat, threshold, false)
}

pub(super) fn stat_at_most(stat: &str, threshold: f64) -> ModTag {
    stat_threshold(stat, threshold, true)
}

fn stat_threshold_stat(stat: &str, other: &str, upper: bool) -> ModTag {
    ModTag::StatThreshold(StatThresholdTag {
        stat: stat.to_owned(),
        upper,
        threshold_stat: Some(other.to_owned()),
        ..StatThresholdTag::default()
    })
}

/// The stat is not lower than the stat `other`.
pub(super) fn stat_at_least_stat(stat: &str, other: &str) -> ModTag {
    stat_threshold_stat(stat, other, false)
}

/// The stat is not higher than the stat `other`.
pub(super) fn stat_at_most_stat(stat: &str, other: &str) -> ModTag {
    stat_threshold_stat(stat, other, true)
}

fn mult_threshold(var: &str, threshold: f64) -> MultiplierThresholdTag {
    MultiplierThresholdTag {
        var: var.to_owned(),
        threshold: Some(threshold),
        ..MultiplierThresholdTag::default()
    }
}

pub(super) fn mult_at_least(var: &str, threshold: f64) -> ModTag {
    ModTag::MultiplierThreshold(mult_threshold(var, threshold))
}

pub(super) fn mult_at_most(var: &str, threshold: f64) -> ModTag {
    ModTag::MultiplierThreshold(MultiplierThresholdTag {
        upper: true,
        ..mult_threshold(var, threshold)
    })
}

pub(super) fn mult_equals(var: &str, threshold: f64) -> ModTag {
    ModTag::MultiplierThreshold(MultiplierThresholdTag {
        equals: true,
        ..mult_threshold(var, threshold)
    })
}

/// The sum of several multipliers is at least `threshold`.
pub(super) fn mults_at_least(vars: &[&str], threshold: f64) -> ModTag {
    ModTag::MultiplierThreshold(MultiplierThresholdTag {
        var_list: owned(vars),
        ..mult_threshold("", threshold)
    })
}

const fn skill_type_tag(name: &str, neg: bool) -> ModTag {
    ModTag::SkillType {
        skill_type: skill_type_id(name),
        neg,
    }
}

pub(super) const fn skill_type(name: &str) -> ModTag {
    skill_type_tag(name, false)
}

pub(super) const fn not_skill_type(name: &str) -> ModTag {
    skill_type_tag(name, true)
}

pub(super) fn any_skill_type(names: &[&str]) -> ModTag {
    let mut skill_types = Vec::with_capacity(names.len());
    for &name in names {
        skill_types.push(skill_type_id(name));
    }
    ModTag::SkillTypeList {
        skill_types,
        neg: false,
    }
}

fn skill_names(names: &[&str], include_transfigured: bool) -> ModTag {
    ModTag::SkillName(SkillNameTag {
        skill_names: owned(names),
        include_transfigured,
        ..SkillNameTag::default()
    })
}

/// The skill, its transfigured versions, or its Vaal version.
pub(super) fn skill(name: &str) -> ModTag {
    skill_names(&[name], true)
}

/// One of the skills, their transfigured versions, or their Vaal versions.
pub(super) fn skills(names: &[&str]) -> ModTag {
    skill_names(names, true)
}

/// Only the skill with this name.
pub(super) fn skill_exact(name: &str) -> ModTag {
    skill_names(&[name], false)
}

/// Only the skills with these names.
pub(super) fn skills_exact(names: &[&str]) -> ModTag {
    skill_names(names, false)
}

pub(super) fn skill_id(skill_id: &str) -> ModTag {
    ModTag::SkillId {
        skill_id: skill_id.to_owned(),
    }
}

pub(super) fn skill_parts(parts: &[u32]) -> ModTag {
    ModTag::SkillPart {
        skill_parts: parts.to_vec(),
        neg: false,
    }
}

pub(super) fn slot(name: &str) -> ModTag {
    ModTag::SlotName {
        slot_name: name.to_owned(),
        neg: false,
    }
}

pub(super) fn slots(names: &[&str]) -> ModTag {
    ModTag::SlotNameList {
        slot_names: owned(names),
        neg: false,
    }
}

pub(super) const fn slot_number(num: u32) -> ModTag {
    ModTag::SlotNumber { num }
}

pub(super) fn global_effect(effect_type: &str, effect_name: &str) -> ModTag {
    ModTag::GlobalEffect {
        effect_type: effect_type.to_owned(),
        effect_name: effect_name.to_owned(),
    }
}

/// Marks a modifier of an item as not local (`Global`).
pub(super) fn global() -> ModTag {
    global_effect("Global", "")
}

pub(super) fn global_unscalable() -> [ModTag; 2] {
    [global(), ModTag::Unscalable]
}

pub(super) fn buff_unscalable() -> [ModTag; 2] {
    [global_effect("Buff", ""), ModTag::Unscalable]
}

pub(super) const fn mod_flag_or(mod_flags: ModFlags) -> ModTag {
    ModTag::ModFlagOr { mod_flags }
}

pub(super) const fn keyword_flag_and(keyword_flags: KeywordFlags) -> ModTag {
    ModTag::KeywordFlagAnd { keyword_flags }
}

pub(super) fn distance_ramp(points: &[(f64, f64)]) -> ModTag {
    ModTag::DistanceRamp {
        ramp: points.to_vec(),
    }
}

pub(super) const fn melee_proximity(max_factor: f64) -> ModTag {
    ModTag::MeleeProximity { max_factor }
}

/// Applies to the gems in the item that has the modifier (`{SlotName}`).
pub(super) fn socketed() -> ModTag {
    ModTag::SocketedIn(SocketedInTag::default())
}

pub(super) fn socketed_in(slot: &str) -> ModTag {
    ModTag::SocketedIn(SocketedInTag {
        slot_name: Some(slot.to_owned()),
        ..SocketedInTag::default()
    })
}
