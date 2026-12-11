//! Short constructors of modifier tags for the parser tables.

use pob_core::mod_db::{
    ItemConditionTag, ItemScope, ModTag, MultiplierTag, MultiplierThresholdTag, PerStatTag,
    PercentStatTag, SocketedInTag, StatThresholdTag,
};

use crate::calc::skill_type_id;

fn owned(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

pub(super) fn condition(var: &str) -> ModTag {
    ModTag::condition(var)
}

pub(super) fn any_condition(vars: &[&str]) -> ModTag {
    ModTag::ConditionList {
        var_list: owned(vars),
        neg: false,
    }
}

pub(super) fn actor_condition(actor: &str, var: &str) -> ModTag {
    ModTag::ActorCondition {
        actor: Some(actor.to_owned()),
        var: Some(var.to_owned()),
        neg: false,
    }
}

pub(super) fn enemy_condition(var: &str) -> ModTag {
    actor_condition("enemy", var)
}

/// A condition of the own actor.
pub(super) fn own_condition(var: &str) -> ModTag {
    ModTag::ActorCondition {
        actor: None,
        var: Some(var.to_owned()),
        neg: false,
    }
}

/// The query is for `actor`.
pub(super) fn on_actor(actor: &str) -> ModTag {
    ModTag::ActorCondition {
        actor: Some(actor.to_owned()),
        var: None,
        neg: false,
    }
}

pub(super) fn any_actor_condition(actor: &str, vars: &[&str]) -> ModTag {
    ModTag::ActorConditionList {
        actor: actor.to_owned(),
        var_list: owned(vars),
        neg: false,
    }
}

pub(super) fn skill_type(name: &str) -> ModTag {
    ModTag::SkillType {
        skill_type: skill_type_id(name),
        neg: false,
    }
}

pub(super) fn any_skill_type(names: &[&str]) -> ModTag {
    ModTag::SkillTypeList {
        skill_types: names.iter().map(|name| skill_type_id(name)).collect(),
        neg: false,
    }
}

pub(super) fn skill_id(id: &str) -> ModTag {
    ModTag::SkillId {
        skill_id: id.to_owned(),
    }
}

pub(super) fn skill_parts(parts: &[u32]) -> ModTag {
    ModTag::SkillPart {
        skill_parts: parts.to_vec(),
        neg: false,
    }
}

pub(super) fn base_flag(flag: &str) -> ModTag {
    ModTag::BaseFlag {
        base_flag: flag.to_owned(),
        neg: false,
    }
}

pub(super) fn multiplier(var: &str) -> ModTag {
    ModTag::multiplier(var)
}

pub(super) fn multipliers(vars: &[&str]) -> ModTag {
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

pub(super) fn stat_at_least(stat: &str, threshold: f64) -> ModTag {
    ModTag::StatThreshold(StatThresholdTag {
        stat: stat.to_owned(),
        threshold,
        ..StatThresholdTag::default()
    })
}

/// The sum of `stats` is at least `threshold`.
pub(super) fn stats_at_least(stats: &[&str], threshold: f64) -> ModTag {
    ModTag::StatSumThreshold {
        stat_list: owned(stats),
        threshold,
    }
}

pub(super) fn stat_at_least_stat(stat: &str, threshold_stat: &str) -> ModTag {
    ModTag::StatThreshold(StatThresholdTag {
        stat: stat.to_owned(),
        threshold_stat: Some(threshold_stat.to_owned()),
        ..StatThresholdTag::default()
    })
}

/// The multiplier `var` is at least `threshold`.
pub(super) fn at_least(var: &str, threshold: f64) -> ModTag {
    ModTag::MultiplierThreshold(MultiplierThresholdTag {
        var: var.to_owned(),
        threshold: Some(threshold),
        ..MultiplierThresholdTag::default()
    })
}

pub(super) fn global_limit(limit: f64, key: &str) -> ModTag {
    ModTag::GlobalLimit {
        limit,
        key: key.to_owned(),
    }
}

pub(super) fn global_effect(effect_type: &str, effect_name: &str) -> ModTag {
    ModTag::GlobalEffect {
        effect_type: effect_type.to_owned(),
        effect_name: effect_name.to_owned(),
    }
}

pub(super) const fn slot_number(num: u32) -> ModTag {
    ModTag::SlotNumber { num }
}

pub(super) fn slot_name(name: &str) -> ModTag {
    ModTag::SlotName {
        slot_name: name.to_owned(),
        neg: false,
    }
}

pub(super) fn any_slot(names: &[&str]) -> ModTag {
    ModTag::SlotNameList {
        slot_names: owned(names),
        neg: false,
    }
}

pub(super) fn socketed_in(slot: &str) -> ModTag {
    ModTag::SocketedIn(SocketedInTag {
        slot_name: Some(slot.to_owned()),
        ..SocketedInTag::default()
    })
}

pub(super) fn item_condition(slot: &str) -> ModTag {
    ModTag::ItemCondition(ItemConditionTag {
        item_slot: slot.to_owned(),
        ..ItemConditionTag::default()
    })
}

pub(super) fn distance_ramp(points: &[(f64, f64)]) -> ModTag {
    ModTag::DistanceRamp {
        ramp: points.to_vec(),
    }
}

/// Changes one field of a tag. A field that the tag does not have stays unchanged.
pub(super) trait TagFields: Sized {
    fn negated(self) -> Self;
    fn upper(self) -> Self;
    fn div(self, div: f64) -> Self;
    fn limit(self, limit: f64) -> Self;
    fn limit_var(self, var: &str) -> Self;
    fn limit_total(self) -> Self;
    fn floored(self) -> Self;
    fn actor(self, actor: &str) -> Self;
    fn keyword(self, keyword: &str) -> Self;
    fn rarity(self, rarity: &str) -> Self;
    fn search(self, text: &str) -> Self;
    fn corrupted(self) -> Self;
    fn scope(self, scope: ItemScope) -> Self;
    fn excluding_self(self) -> Self;
}

impl TagFields for ModTag {
    fn negated(mut self) -> Self {
        match &mut self {
            Self::Condition { neg, .. }
            | Self::ConditionList { neg, .. }
            | Self::ActorCondition { neg, .. }
            | Self::ActorConditionList { neg, .. }
            | Self::SkillType { neg, .. }
            | Self::SkillTypeList { neg, .. }
            | Self::SlotName { neg, .. }
            | Self::SlotNameList { neg, .. }
            | Self::BaseFlag { neg, .. } => *neg = true,
            Self::SkillName(tag) => tag.neg = true,
            Self::ItemCondition(tag) => tag.neg = true,
            _ => {}
        }
        self
    }

    fn upper(mut self) -> Self {
        match &mut self {
            Self::StatThreshold(tag) => tag.upper = true,
            Self::MultiplierThreshold(tag) => tag.upper = true,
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
            _ => {}
        }
        self
    }

    fn limit_var(mut self, var: &str) -> Self {
        match &mut self {
            Self::Multiplier(tag) => tag.limit_var = Some(var.to_owned()),
            Self::PerStat(tag) => tag.limit_var = Some(var.to_owned()),
            _ => {}
        }
        self
    }

    fn limit_total(mut self) -> Self {
        match &mut self {
            Self::Multiplier(tag) => tag.limit_total = true,
            Self::PerStat(tag) => tag.limit_total = true,
            _ => {}
        }
        self
    }

    fn floored(mut self) -> Self {
        if let Self::PercentStat(tag) = &mut self {
            tag.floor = true;
        }
        self
    }

    fn actor(mut self, actor: &str) -> Self {
        let actor = Some(actor.to_owned());
        match &mut self {
            Self::Multiplier(tag) => tag.actor = actor,
            Self::MultiplierThreshold(tag) => tag.actor = actor,
            Self::PerStat(tag) => tag.actor = actor,
            Self::PercentStat(tag) => tag.actor = actor,
            Self::ActorCondition { actor: field, .. } => *field = actor,
            _ => {}
        }
        self
    }

    fn keyword(mut self, keyword: &str) -> Self {
        if let Self::SocketedIn(tag) = &mut self {
            tag.keyword = Some(keyword.to_owned());
        }
        self
    }

    fn rarity(mut self, rarity: &str) -> Self {
        if let Self::ItemCondition(tag) = &mut self {
            tag.rarity_cond = Some(rarity.to_owned());
        }
        self
    }

    fn search(mut self, text: &str) -> Self {
        if let Self::ItemCondition(tag) = &mut self {
            tag.search_cond = Some(text.to_owned());
        }
        self
    }

    fn corrupted(mut self) -> Self {
        if let Self::ItemCondition(tag) = &mut self {
            tag.corrupted_cond = Some(true);
        }
        self
    }

    fn scope(mut self, scope: ItemScope) -> Self {
        if let Self::ItemCondition(tag) = &mut self {
            tag.scope = scope;
        }
        self
    }

    fn excluding_self(mut self) -> Self {
        if let Self::ItemCondition(tag) = &mut self {
            tag.exclude_self = true;
        }
        self
    }
}
