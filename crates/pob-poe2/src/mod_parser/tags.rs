//! Short constructors of modifier tags for the parser tables.

use pob_core::mod_db::{
    ItemConditionTag, ModTag, MultiplierThresholdTag, SocketedInTag, StatThresholdTag,
};
pub(super) use pob_core::mod_parser::tags::{
    TagFields, actor_condition, enemy_condition, global_limit, multipliers, on_actor, per_stat,
    per_stats, percent_stat,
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

/// A condition of the own actor.
pub(super) fn own_condition(var: &str) -> ModTag {
    ModTag::ActorCondition {
        actor: None,
        var: Some(var.to_owned()),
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
