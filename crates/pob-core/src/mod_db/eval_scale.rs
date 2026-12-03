//! Value-scaling tags: multiplier, per-stat, and distance ramp.

use super::config::EvalConfig;
use super::query;
use super::store::ModStore;
use super::tags::{MultiplierTag, PerStatTag};
use super::types::ModValue;

/// Epsilon that `PoB` adds before `floor` to absorb float error.
const FLOOR_EPSILON: f64 = 0.0001;

/// Applies `f` to the number in `value`, or to the `"value"` entry of a list value.
fn map_number(value: &mut ModValue, f: impl FnOnce(f64) -> f64) {
    match value {
        ModValue::Number(n) => *n = f(*n),
        ModValue::ListEntry(map) => {
            if let Some(ModValue::Number(n)) = map.get_mut("value") {
                *n = f(*n);
            }
        }
        ModValue::Bool(_) | ModValue::Text(_) => {}
    }
}

/// Looks up an actor store. `None` names the context store itself.
fn resolve_actor<'a>(ctx: &'a dyn ModStore, actor: Option<&str>) -> Option<&'a dyn ModStore> {
    match actor {
        None => Some(ctx),
        Some(name) => query::find_actor(ctx, name),
    }
}

/// Returns the fixed limit, or the limit read from a multiplier.
fn resolve_limit(
    ctx: &dyn ModStore,
    limit: Option<f64>,
    limit_var: Option<&str>,
    cfg: &EvalConfig,
) -> Option<f64> {
    limit.or_else(|| Some(query::get_multiplier(ctx, limit_var?, cfg, false)))
}

/// Shared tail of `Multiplier` and `PerStat`: limit, scale, and add base.
fn scale_value(
    value: &mut ModValue,
    raw: f64,
    div: Option<f64>,
    limit: Option<f64>,
    (limit_total, base): (bool, f64),
) {
    let mut mult = (raw / div.unwrap_or(1.0) + FLOOR_EPSILON).floor();
    let mut total_limit = None;
    if let Some(limit) = limit {
        if limit_total {
            total_limit = Some(limit);
        } else {
            mult = mult.min(limit);
        }
    }
    map_number(value, |n| {
        let scaled = n * mult + base;
        total_limit.map_or(scaled, |limit| scaled.min(limit))
    });
}

/// Applies a `Multiplier` tag. Returns `false` when the named actor is missing.
pub(crate) fn multiplier(
    ctx: &dyn ModStore,
    tag: &MultiplierTag,
    cfg: &EvalConfig,
    value: &mut ModValue,
) -> bool {
    let Some(target) = resolve_actor(ctx, tag.actor.as_deref()) else {
        return false;
    };
    let raw = query::get_multiplier(target, &tag.var, cfg, false);
    let limit = resolve_limit(ctx, tag.limit, tag.limit_var.as_deref(), cfg);
    scale_value(value, raw, tag.div, limit, (tag.limit_total, tag.base));
    true
}

/// Applies a `PerStat` tag.
pub(crate) fn per_stat(
    ctx: &dyn ModStore,
    tag: &PerStatTag,
    cfg: &EvalConfig,
    value: &mut ModValue,
) -> bool {
    let target = tag
        .actor
        .as_deref()
        .and_then(|name| query::find_actor(ctx, name));
    let raw = query::get_stat(target.unwrap_or(ctx), &tag.stat, cfg);
    let limit = resolve_limit(ctx, tag.limit, tag.limit_var.as_deref(), cfg);
    scale_value(value, raw, tag.div, limit, (tag.limit_total, tag.base));
    true
}

/// Applies a `DistanceRamp` tag. Returns `false` without a distance or ramp.
pub(crate) fn distance_ramp(ramp: &[(f64, f64)], cfg: &EvalConfig, value: &mut ModValue) -> bool {
    let (Some(dist), Some(first), Some(last)) = (cfg.distance, ramp.first(), ramp.last()) else {
        return false;
    };
    let factor = if dist <= first.0 {
        first.1
    } else if dist >= last.0 {
        last.1
    } else {
        interpolate(ramp, dist)
    };
    map_number(value, |n| n * factor);
    true
}

/// Linear interpolation inside the first segment whose upper end reaches `dist`.
fn interpolate(ramp: &[(f64, f64)], dist: f64) -> f64 {
    ramp.windows(2).find(|w| dist <= w[1].0).map_or(1.0, |w| {
        w[0].1 + (w[1].1 - w[0].1) * (dist - w[0].0) / (w[1].0 - w[0].0)
    })
}
