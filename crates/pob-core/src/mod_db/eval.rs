//! Tag evaluation for one modifier (`PoB` `ModStore:EvalMod`).

use std::collections::HashMap;

use super::config::EvalConfig;
use super::eval_gate as gate;
use super::eval_item as item;
use super::eval_scale as scale;
use super::store::ModStore;
use super::tags::ModTag;
use super::types::{Mod, ModValue};

/// Running totals for `GlobalLimit` tags, keyed by limit key.
pub type GlobalLimits = HashMap<String, f64>;

/// Applies the tags of `m`. Returns `None` when a tag rejects the modifier.
///
/// `limits` is `Some` for the queries that track `GlobalLimit` tags.
pub(crate) fn eval_mod(
    ctx: &dyn ModStore,
    m: &Mod,
    cfg: &EvalConfig,
    limits: Option<&mut GlobalLimits>,
) -> Option<ModValue> {
    // The gates do not read the value, and a list entry is slow to copy.
    if !m.tags.iter().all(|tag| accepts(ctx, tag, cfg)) {
        return None;
    }
    let mut value = m.value.clone();
    for tag in &m.tags {
        if !scale_value(ctx, tag, cfg, &mut value) {
            return None;
        }
    }
    if let Some(limits) = limits {
        apply_global_limits(&m.tags, &mut value, limits);
    }
    Some(value)
}

/// Applies a `tag` that scales the value. Returns `false` when it rejects the modifier.
fn scale_value(ctx: &dyn ModStore, tag: &ModTag, cfg: &EvalConfig, value: &mut ModValue) -> bool {
    match tag {
        ModTag::Multiplier(t) => scale::multiplier(ctx, t, cfg, value),
        ModTag::PerStat(t) => scale::per_stat(ctx, t, cfg, value),
        ModTag::PercentStat(t) => scale::percent_stat(ctx, t, cfg, value),
        ModTag::DistanceRamp { ramp } => scale::distance_ramp(ramp, cfg, value),
        ModTag::MeleeProximity { max_factor } => scale::melee_proximity(*max_factor, cfg, value),
        ModTag::Limit {
            limit,
            limit_var,
            neg,
        } => {
            scale::limit(ctx, (*limit, limit_var.as_deref()), *neg, cfg, value);
            true
        }
        _ => true,
    }
}

/// Returns `false` when a gating `tag` rejects the modifier. Other tags always accept.
fn accepts(ctx: &dyn ModStore, tag: &ModTag, cfg: &EvalConfig) -> bool {
    match tag {
        ModTag::StatThreshold(t) => gate::stat_threshold(ctx, t, cfg),
        ModTag::MultiplierThreshold(t) => gate::multiplier_threshold(ctx, t, cfg),
        ModTag::Condition { var, neg } => {
            gate::condition(ctx, std::slice::from_ref(var), *neg, cfg)
        }
        ModTag::ConditionList { var_list, neg } => gate::condition(ctx, var_list, *neg, cfg),
        ModTag::ActorCondition { actor, var, neg } => {
            gate::actor_condition(ctx, actor.as_deref(), var.as_deref(), *neg, cfg)
        }
        ModTag::ActorConditionList {
            actor,
            var_list,
            neg,
        } => gate::actor_condition_list(ctx, actor, var_list, *neg, cfg),
        ModTag::StatSumThreshold {
            stat_list,
            threshold,
        } => gate::stat_sum_threshold(ctx, stat_list, *threshold, cfg),
        ModTag::ItemCondition(t) => item::item_condition(ctx, t, cfg),
        ModTag::SocketedIn(t) => item::socketed_in(t, cfg),
        _ => accepts_skill(ctx, tag, cfg),
    }
}

/// Returns `false` when a flag, skill, or slot `tag` rejects the modifier.
fn accepts_skill(ctx: &dyn ModStore, tag: &ModTag, cfg: &EvalConfig) -> bool {
    match tag {
        ModTag::ModFlagOr { mod_flags } => cfg.flags.intersects(*mod_flags),
        ModTag::KeywordFlagAnd { keyword_flags } => cfg.keyword_flags.contains(*keyword_flags),
        ModTag::SkillName(t) => gate::skill_name(ctx, t, cfg),
        ModTag::SkillId { skill_id } => cfg.skill_id.as_ref() == Some(skill_id),
        ModTag::SkillType { skill_type, neg } => cfg.skill_types.contains(skill_type) != *neg,
        ModTag::SkillTypeList { skill_types, neg } => {
            skill_types.iter().any(|t| cfg.skill_types.contains(t)) != *neg
        }
        ModTag::SkillPart { skill_parts, neg } => gate::skill_part(skill_parts, *neg, cfg),
        ModTag::BaseFlag { base_flag, neg } => gate::base_flag(base_flag, *neg, cfg),
        ModTag::SlotName { slot_name, neg } => (cfg.slot_name.as_ref() == Some(slot_name)) != *neg,
        ModTag::SlotNameList { slot_names, neg } => {
            cfg.slot_name
                .as_ref()
                .is_some_and(|slot| slot_names.contains(slot))
                != *neg
        }
        _ => true,
    }
}

/// Clamps the value so the combined total per key stays within the limit.
fn apply_global_limits(tags: &[ModTag], value: &mut ModValue, limits: &mut GlobalLimits) {
    for tag in tags {
        let ModTag::GlobalLimit { limit, key } = tag else {
            continue;
        };
        let used = limits.entry(key.clone()).or_insert(0.0);
        let current = value.as_number().unwrap_or(0.0);
        let allowed = if *used + current > *limit {
            *limit - *used
        } else {
            current
        };
        *used += allowed;
        *value = ModValue::Number(allowed);
    }
}
