//! Gating tags that accept or reject a modifier without changing its value.

use std::iter;

use super::config::EvalConfig;
use super::query;
use super::store::ModStore;
use super::tags::{MultiplierThresholdTag, SkillNameTag, StatThresholdTag};

/// Checks `Condition` and `ConditionList`: any listed condition holds, inverted by `neg`.
pub(crate) fn condition(ctx: &dyn ModStore, vars: &[String], neg: bool, cfg: &EvalConfig) -> bool {
    let matched = vars.iter().any(|var| {
        query::get_condition(ctx, var, cfg, false) || cfg.conditions.get(var) == Some(&true)
    });
    matched != neg
}

/// Reads a condition of another actor. A store without a link to the actor reads its own
/// condition with the actor in the name, for example `EnemyChilled` for `Chilled` of `enemy`.
fn has_actor_condition(ctx: &dyn ModStore, actor: &str, var: &str, cfg: &EvalConfig) -> bool {
    if let Some(target) = query::find_actor(ctx, actor) {
        return query::get_condition(target, var, cfg, false);
    }
    let mut own = actor.to_owned();
    if let Some(first) = own.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    own.push_str(var);
    cfg.actor.as_deref() == Some(actor) || query::get_condition(ctx, &own, cfg, false)
}

/// Checks `ActorCondition`.
pub(crate) fn actor_condition(
    ctx: &dyn ModStore,
    actor: Option<&str>,
    var: Option<&str>,
    neg: bool,
    cfg: &EvalConfig,
) -> bool {
    let matched = match (actor, var) {
        (Some(actor), Some(var)) => has_actor_condition(ctx, actor, var, cfg),
        (None, Some(var)) => query::get_condition(ctx, var, cfg, false),
        (Some(actor), None) => cfg.actor.as_deref() == Some(actor),
        (None, None) => false,
    };
    matched != neg
}

/// Checks `ActorConditionList`: any listed condition of `actor` holds, inverted by `neg`.
pub(crate) fn actor_condition_list(
    ctx: &dyn ModStore,
    actor: &str,
    vars: &[String],
    neg: bool,
    cfg: &EvalConfig,
) -> bool {
    let matched = vars
        .iter()
        .any(|var| has_actor_condition(ctx, actor, var, cfg));
    matched != neg
}

/// Checks `StatSumThreshold`.
pub(crate) fn stat_sum_threshold(
    ctx: &dyn ModStore,
    stats: &[String],
    threshold: f64,
    cfg: &EvalConfig,
) -> bool {
    let sum: f64 = stats
        .iter()
        .map(|stat| query::get_stat(ctx, stat, cfg))
        .sum();
    sum >= threshold
}

/// Checks `StatThreshold`.
pub(crate) fn stat_threshold(ctx: &dyn ModStore, tag: &StatThresholdTag, cfg: &EvalConfig) -> bool {
    let stat = query::get_stat(ctx, &tag.stat, cfg);
    let threshold = tag
        .threshold_stat
        .as_deref()
        .map_or(tag.threshold, |name| query::get_stat(ctx, name, cfg));
    if tag.upper {
        stat <= threshold
    } else {
        stat >= threshold
    }
}

/// Checks `MultiplierThreshold`. Upstream rejects on `equals` when the values differ, and on
/// the plain lower bound as well.
pub(crate) fn multiplier_threshold(
    ctx: &dyn ModStore,
    tag: &MultiplierThresholdTag,
    cfg: &EvalConfig,
) -> bool {
    let Some(target) = query::resolve_actor(ctx, tag.actor.as_deref()) else {
        return false;
    };
    let threshold_target = match tag.threshold_actor.as_deref() {
        None => target,
        Some(name) => match query::find_actor(ctx, name) {
            Some(actor) => actor,
            None => return false,
        },
    };
    let mult = query::multiplier_sum(target, &tag.var, &tag.var_list, cfg);
    let threshold = tag.threshold.unwrap_or_else(|| {
        tag.threshold_var.as_deref().map_or(0.0, |var| {
            query::get_multiplier(threshold_target, var, cfg, false)
        })
    });
    !((tag.upper && mult > threshold)
        || (tag.equals && (mult - threshold).abs() > f64::EPSILON)
        || (!tag.upper && mult < threshold))
}

/// Looks up the game ID of a gem name (`calcLib.getGameIdFromGemName(name, true)`).
fn game_id<'a>(ctx: &'a dyn ModStore, name: &str) -> Option<&'a str> {
    let lower = name.to_lowercase();
    iter::successors(Some(ctx), |s| s.state().parent)
        .find_map(|s| s.state().gem_game_ids.get(&lower))
        .map(String::as_str)
}

/// Checks `SkillName` ignoring case.
pub(crate) fn skill_name(ctx: &dyn ModStore, tag: &SkillNameTag, cfg: &EvalConfig) -> bool {
    let current = if tag.summon_skill {
        cfg.summon_skill_name.as_deref()
    } else {
        cfg.skill_name.as_deref()
    }
    .unwrap_or("");
    let matched = if tag.include_transfigured {
        let wanted = game_id(ctx, current).unwrap_or("");
        tag.skill_names
            .iter()
            .any(|name| game_id(ctx, name) == Some(wanted))
    } else {
        let current = current.to_lowercase();
        let lower = |name: &String| name.to_lowercase();
        tag.skill_names
            .iter()
            .map(lower)
            .any(|name| name == current)
            || tag
                .name_parts
                .iter()
                .map(lower)
                .any(|part| current.contains(&part))
    };
    matched != tag.neg
}

/// Checks `SkillPart`.
pub(crate) fn skill_part(parts: &[u32], neg: bool, cfg: &EvalConfig) -> bool {
    cfg.skill_part.is_some_and(|part| parts.contains(&part)) != neg
}

/// Checks `BaseFlag`.
pub(crate) fn base_flag(flag: &str, neg: bool, cfg: &EvalConfig) -> bool {
    cfg.base_flags.contains(flag) != neg
}
