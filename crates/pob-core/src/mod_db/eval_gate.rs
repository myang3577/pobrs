//! Gating tags that accept or reject a modifier without changing its value.

use super::config::EvalConfig;
use super::query;
use super::store::ModStore;
use super::tags::StatThresholdTag;

/// Checks `Condition` and `ConditionList`: any listed condition holds, inverted by `neg`.
pub(crate) fn condition(ctx: &dyn ModStore, vars: &[String], neg: bool, cfg: &EvalConfig) -> bool {
    let matched = vars.iter().any(|var| {
        query::get_condition(ctx, var, cfg, false) || cfg.conditions.get(var) == Some(&true)
    });
    matched != neg
}

/// Checks `ActorCondition`.
pub(crate) fn actor_condition(
    ctx: &dyn ModStore,
    actor: Option<&str>,
    var: Option<&str>,
    neg: bool,
    cfg: &EvalConfig,
) -> bool {
    let target = match actor {
        None => Some(ctx),
        Some(name) => query::find_actor(ctx, name),
    };
    let matched = match (target, var) {
        (Some(target), Some(var)) => query::get_condition(target, var, cfg, false),
        _ => actor.is_some() && actor == cfg.actor.as_deref(),
    };
    matched != neg
}

/// Checks `StatThreshold`.
pub(crate) fn stat_threshold(ctx: &dyn ModStore, tag: &StatThresholdTag, cfg: &EvalConfig) -> bool {
    let stat = query::get_stat(ctx, &tag.stat, cfg);
    if tag.upper {
        stat <= tag.threshold
    } else {
        stat >= tag.threshold
    }
}

/// Checks `SkillName` ignoring case.
pub(crate) fn skill_name(names: &[String], neg: bool, cfg: &EvalConfig) -> bool {
    let current = cfg.skill_name.as_deref().unwrap_or("").to_lowercase();
    let matched = names.iter().any(|name| name.to_lowercase() == current);
    matched != neg
}
