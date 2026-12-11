//! Constructors for the tags of the parser tables.

use pob_core::mod_db::{
    KeywordFlags, ModFlags, ModTag, MultiplierTag, MultiplierThresholdTag, PerStatTag,
    PercentStatTag, SkillNameTag, SocketSpec, SocketedInTag, StatThresholdTag,
};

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

/// The query is for `actor`.
pub(super) fn actor(actor: &str) -> ModTag {
    ModTag::ActorCondition {
        actor: Some(actor.to_owned()),
        var: None,
        neg: false,
    }
}

pub(super) fn actor_cond(actor: &str, var: &str) -> ModTag {
    ModTag::ActorCondition {
        actor: Some(actor.to_owned()),
        var: Some(var.to_owned()),
        neg: false,
    }
}

pub(super) fn enemy_cond(var: &str) -> ModTag {
    actor_cond("enemy", var)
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

/// Scales by the sum of several multipliers.
pub(super) fn mults(vars: &[&str]) -> ModTag {
    ModTag::Multiplier(MultiplierTag {
        var_list: owned(vars),
        ..MultiplierTag::default()
    })
}

pub(super) fn per_stat(stat: &str) -> ModTag {
    ModTag::PerStat(PerStatTag {
        stat: stat.to_owned(),
        ..PerStatTag::default()
    })
}

/// Scales by the sum of several stats.
pub(super) fn per_stats(stats: &[&str]) -> ModTag {
    ModTag::PerStat(PerStatTag {
        stat_list: owned(stats),
        ..PerStatTag::default()
    })
}

pub(super) fn percent_stat(stat: &str, percent: f64) -> ModTag {
    ModTag::PercentStat(PercentStatTag {
        stat: stat.to_owned(),
        percent: Some(percent),
        ..PercentStatTag::default()
    })
}

/// Caps the sum of the modifiers that share `key`.
pub(super) fn global_limit(limit: f64, key: &str) -> ModTag {
    ModTag::GlobalLimit {
        limit,
        key: key.to_owned(),
    }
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

pub(super) const fn skill_type(skill_type: u32) -> ModTag {
    ModTag::SkillType {
        skill_type,
        neg: false,
    }
}

pub(super) const fn not_skill_type(skill_type: u32) -> ModTag {
    ModTag::SkillType {
        skill_type,
        neg: true,
    }
}

pub(super) fn any_skill_type(skill_types: &[u32]) -> ModTag {
    ModTag::SkillTypeList {
        skill_types: skill_types.to_vec(),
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

/// Optional fields of a tag. A tag that does not have the field stays unchanged.
pub(super) trait TagFields: Sized {
    /// Reads the multiplier or stat from another actor.
    fn actor(self, actor: &str) -> Self;
    fn div(self, div: f64) -> Self;
    fn limit(self, limit: f64) -> Self;
    /// The limit applies to the scaled value.
    fn limit_total(self) -> Self;
    /// The limit is a lower bound of the scaled value.
    fn limit_neg_total(self) -> Self;
    /// Rounds the scaled stat down before it multiplies the value.
    fn floor(self) -> Self;
    fn keyword(self, keyword: &str) -> Self;
    fn color(self, color: &str) -> Self;
    fn sockets(self, sockets: SocketSpec) -> Self;
}

impl TagFields for ModTag {
    fn actor(mut self, name: &str) -> Self {
        let name = Some(name.to_owned());
        match &mut self {
            Self::ActorCondition { actor, .. } => *actor = name,
            Self::Multiplier(tag) => tag.actor = name,
            Self::PerStat(tag) => tag.actor = name,
            Self::PercentStat(tag) => tag.actor = name,
            Self::MultiplierThreshold(tag) => tag.actor = name,
            _ => {}
        }
        self
    }

    fn div(mut self, div: f64) -> Self {
        match &mut self {
            Self::Multiplier(tag) => tag.div = Some(div),
            Self::PerStat(tag) => tag.div = Some(div),
            _ => {}
        }
        self
    }

    fn limit(mut self, limit: f64) -> Self {
        match &mut self {
            Self::Multiplier(tag) => tag.limit = Some(limit),
            Self::PerStat(tag) => tag.limit = Some(limit),
            Self::PercentStat(tag) => tag.limit = Some(limit),
            _ => {}
        }
        self
    }

    fn limit_total(mut self) -> Self {
        match &mut self {
            Self::Multiplier(tag) => tag.limit_total = true,
            Self::PerStat(tag) => tag.limit_total = true,
            Self::PercentStat(tag) => tag.limit_total = true,
            _ => {}
        }
        self
    }

    fn limit_neg_total(mut self) -> Self {
        if let Self::Multiplier(tag) = &mut self {
            tag.limit_neg_total = true;
        }
        self
    }

    fn floor(mut self) -> Self {
        if let Self::PercentStat(tag) = &mut self {
            tag.floor = true;
        }
        self
    }

    fn keyword(mut self, keyword: &str) -> Self {
        if let Self::SocketedIn(tag) = &mut self {
            tag.keyword = Some(keyword.to_owned());
        }
        self
    }

    fn color(mut self, color: &str) -> Self {
        if let Self::SocketedIn(tag) = &mut self {
            tag.socket_color = Some(color.to_owned());
        }
        self
    }

    fn sockets(mut self, sockets: SocketSpec) -> Self {
        if let Self::SocketedIn(tag) = &mut self {
            tag.sockets = Some(sockets);
        }
        self
    }
}
