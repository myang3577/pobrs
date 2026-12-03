//! Tag evaluation for one modifier (`PoB` `ModStore:EvalMod`).

use std::collections::HashMap;

use super::config::EvalConfig;
use super::eval_gate as gate;
use super::eval_scale as scale;
use super::store::ModStore;
use super::tags::ModTag;
use super::types::{Mod, ModValue};

/// Running totals for `GlobalLimit` tags, keyed by limit key.
pub type GlobalLimits = HashMap<String, f64>;

/// Applies the tags of `m` in order. Returns `None` when a tag rejects the modifier.
///
/// `limits` is `Some` for the queries that track `GlobalLimit` tags.
pub(crate) fn eval_mod(
    ctx: &dyn ModStore,
    m: &Mod,
    cfg: &EvalConfig,
    limits: Option<&mut GlobalLimits>,
) -> Option<ModValue> {
    let mut value = m.value.clone();
    for tag in &m.tags {
        if !apply_tag(ctx, tag, cfg, &mut value) {
            return None;
        }
    }
    if let Some(limits) = limits {
        apply_global_limits(&m.tags, &mut value, limits);
    }
    Some(value)
}

/// Returns `false` when `tag` rejects the modifier.
fn apply_tag(ctx: &dyn ModStore, tag: &ModTag, cfg: &EvalConfig, value: &mut ModValue) -> bool {
    match tag {
        ModTag::Multiplier(t) => scale::multiplier(ctx, t, cfg, value),
        ModTag::PerStat(t) => scale::per_stat(ctx, t, cfg, value),
        ModTag::DistanceRamp { ramp } => scale::distance_ramp(ramp, cfg, value),
        ModTag::StatThreshold(t) => gate::stat_threshold(ctx, t, cfg),
        ModTag::Condition { var, neg } => {
            gate::condition(ctx, std::slice::from_ref(var), *neg, cfg)
        }
        ModTag::ConditionList { var_list, neg } => gate::condition(ctx, var_list, *neg, cfg),
        ModTag::ActorCondition { actor, var, neg } => {
            gate::actor_condition(ctx, actor.as_deref(), var.as_deref(), *neg, cfg)
        }
        ModTag::ModFlagOr { mod_flags } => cfg.flags.intersects(*mod_flags),
        ModTag::KeywordFlagOr { keyword_flags } => cfg.keyword_flags.intersects(*keyword_flags),
        ModTag::SkillName { skill_names, neg } => gate::skill_name(skill_names, *neg, cfg),
        ModTag::SkillId { skill_id } => cfg.skill_id.as_ref() == Some(skill_id),
        ModTag::SkillType { skill_type, neg } => cfg.skill_types.contains(skill_type) != *neg,
        ModTag::SlotNumber { num } => cfg.slot_number == Some(*num),
        ModTag::SlotName { slot_name, neg } => (cfg.slot_name.as_ref() == Some(slot_name)) != *neg,
        ModTag::GlobalEffect { .. } | ModTag::GlobalLimit { .. } | ModTag::Unscalable => true,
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
