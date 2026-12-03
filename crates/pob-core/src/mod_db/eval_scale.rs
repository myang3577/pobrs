//! Value-scaling tags: multiplier, per-stat, percent-stat, limit, and distance tags.

use super::config::EvalConfig;
use super::query::{self, resolve_actor};
use super::store::ModStore;
use super::tags::{MultiplierTag, PerStatTag, PercentStatTag};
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

/// Returns the fixed limit, or the limit read from a multiplier.
fn resolve_limit(
    ctx: &dyn ModStore,
    limit: Option<f64>,
    limit_var: Option<&str>,
    cfg: &EvalConfig,
) -> Option<f64> {
    limit.or_else(|| Some(query::get_multiplier(ctx, limit_var?, cfg, false)))
}

/// Where a limit applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LimitMode {
    /// Caps the multiplier.
    Multiplier,
    /// Caps the scaled value from above (`limitTotal`).
    Total,
    /// Bounds the scaled value from below (`limitNegTotal`).
    NegTotal,
}

/// Parameters of the shared tail of `Multiplier` and `PerStat`.
struct Scaling {
    div: f64,
    no_floor: bool,
    invert: bool,
    base: f64,
    limit: Option<(f64, LimitMode)>,
}

/// Shared tail of `Multiplier` and `PerStat`: limit, scale, and add base.
fn scale_value(value: &mut ModValue, raw: f64, scaling: &Scaling) {
    let quotient = raw / scaling.div;
    let mut mult = if scaling.no_floor {
        quotient
    } else {
        (quotient + FLOOR_EPSILON).floor()
    };
    let mut bound = None;
    match scaling.limit {
        Some((limit, LimitMode::Multiplier)) => mult = mult.min(limit),
        other => bound = other,
    }
    if scaling.invert && mult != 0.0 {
        mult = 1.0 / mult;
    }
    map_number(value, |n| {
        let scaled = n * mult + scaling.base;
        match bound {
            Some((limit, LimitMode::Total)) => scaled.min(limit),
            Some((limit, LimitMode::NegTotal)) => scaled.max(limit),
            _ => scaled,
        }
    });
}

/// Returns the divisor: the multiplier `div_var` if set, else `div`, else 1.
fn divisor(ctx: &dyn ModStore, div: Option<f64>, div_var: Option<&str>, cfg: &EvalConfig) -> f64 {
    match div_var {
        Some(var) => query::get_multiplier(ctx, var, cfg, false),
        None => div.unwrap_or(1.0),
    }
}

/// Returns the limit of a `Multiplier` tag and where it applies.
fn multiplier_limit(
    limit_target: &dyn ModStore,
    tag: &MultiplierTag,
    cfg: &EvalConfig,
) -> Option<(f64, LimitMode)> {
    let limit = tag
        .limit
        .or_else(|| {
            let var = tag.limit_var.as_deref()?;
            Some(query::get_multiplier(limit_target, var, cfg, false))
        })
        .or_else(|| {
            let stat = tag.limit_stat.as_deref()?;
            Some(query::get_stat(limit_target, stat, cfg))
        })?;
    let mode = if tag.limit_total {
        LimitMode::Total
    } else if tag.limit_neg_total {
        LimitMode::NegTotal
    } else {
        LimitMode::Multiplier
    };
    Some((limit, mode))
}

/// Applies a `Multiplier` tag. Returns `false` when a named actor is missing.
pub(crate) fn multiplier(
    ctx: &dyn ModStore,
    tag: &MultiplierTag,
    cfg: &EvalConfig,
    value: &mut ModValue,
) -> bool {
    let (Some(target), Some(limit_target)) = (
        resolve_actor(ctx, tag.actor.as_deref()),
        resolve_actor(ctx, tag.limit_actor.as_deref()),
    ) else {
        return false;
    };
    let raw = query::multiplier_sum(target, &tag.var, &tag.var_list, cfg);
    let scaling = Scaling {
        div: divisor(ctx, tag.div, tag.div_var.as_deref(), cfg),
        no_floor: tag.no_floor,
        invert: tag.invert,
        base: tag.base,
        limit: multiplier_limit(limit_target, tag, cfg),
    };
    scale_value(value, raw, &scaling);
    true
}

/// Reads the stat of a `PerStat` or `PercentStat` tag from its actor. A missing actor means the
/// own store.
fn tag_stat(
    ctx: &dyn ModStore,
    actor: Option<&str>,
    (stat, stat_list): (&str, &[String]),
    cfg: &EvalConfig,
) -> f64 {
    let target = actor.and_then(|name| query::find_actor(ctx, name));
    let target = target.unwrap_or(ctx);
    if stat_list.is_empty() {
        query::get_stat(target, stat, cfg)
    } else {
        stat_list
            .iter()
            .map(|stat| query::get_stat(target, stat, cfg))
            .sum()
    }
}

/// Returns the limit of a `PerStat` or `PercentStat` tag.
fn stat_tag_limit(
    ctx: &dyn ModStore,
    (limit, limit_var, limit_total): (Option<f64>, Option<&str>, bool),
    cfg: &EvalConfig,
) -> Option<(f64, LimitMode)> {
    let mode = if limit_total {
        LimitMode::Total
    } else {
        LimitMode::Multiplier
    };
    resolve_limit(ctx, limit, limit_var, cfg).map(|limit| (limit, mode))
}

/// Applies a `PerStat` tag.
pub(crate) fn per_stat(
    ctx: &dyn ModStore,
    tag: &PerStatTag,
    cfg: &EvalConfig,
    value: &mut ModValue,
) -> bool {
    let raw = tag_stat(ctx, tag.actor.as_deref(), (&tag.stat, &tag.stat_list), cfg);
    let scaling = Scaling {
        div: divisor(ctx, tag.div, tag.div_var.as_deref(), cfg),
        no_floor: false,
        invert: false,
        base: tag.base,
        limit: stat_tag_limit(
            ctx,
            (tag.limit, tag.limit_var.as_deref(), tag.limit_total),
            cfg,
        ),
    };
    scale_value(value, raw, &scaling);
    true
}

/// Applies a `PercentStat` tag: `ceil(value * mult + base)`, where `mult` is a percentage of the
/// stat.
pub(crate) fn percent_stat(
    ctx: &dyn ModStore,
    tag: &PercentStatTag,
    cfg: &EvalConfig,
    value: &mut ModValue,
) -> bool {
    let stat = tag_stat(ctx, tag.actor.as_deref(), (&tag.stat, &tag.stat_list), cfg);
    let percent = tag.percent.or_else(|| {
        let var = tag.percent_var.as_deref()?;
        Some(query::get_multiplier(ctx, var, cfg, false))
    });
    // Upstream reads `GetMultiplier(nil)` without `percent` and `percentVar`. That is 0, not 1.
    let mut mult = stat * percent.map_or(0.0, |p| p / 100.0);
    if tag.floor {
        mult = mult.floor();
    }
    let limit = stat_tag_limit(
        ctx,
        (tag.limit, tag.limit_var.as_deref(), tag.limit_total),
        cfg,
    );
    let mut total_limit = None;
    match limit {
        Some((limit, LimitMode::Multiplier)) => mult = mult.min(limit),
        Some((limit, _)) => total_limit = Some(limit),
        None => {}
    }
    map_number(value, |n| {
        let scaled = (n * mult + tag.base).ceil();
        total_limit.map_or(scaled, |limit| scaled.min(limit))
    });
    true
}

/// Applies a `Limit` tag: the value is at most the limit, or with `neg` at least `-limit`.
pub(crate) fn limit(
    ctx: &dyn ModStore,
    (limit, limit_var): (Option<f64>, Option<&str>),
    neg: bool,
    cfg: &EvalConfig,
    value: &mut ModValue,
) {
    if let Some(limit) = resolve_limit(ctx, limit, limit_var, cfg) {
        map_number(value, |n| if neg { n.max(-limit) } else { n.min(limit) });
    }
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

/// Applies a `MeleeProximity` tag. Returns `false` without a distance.
pub(crate) fn melee_proximity(max_factor: f64, cfg: &EvalConfig, value: &mut ModValue) -> bool {
    let Some(dist) = cfg.distance else {
        return false;
    };
    // The ranges leave gaps (15 to 16 and 39 to 40), as upstream does.
    if dist <= 15.0 {
        map_number(value, |n| n * max_factor);
    } else if (16.0..=39.0).contains(&dist) {
        map_number(value, |n| {
            n * (max_factor - (max_factor / 25.0) * (dist - 15.0))
        });
    } else if dist >= 40.0 {
        map_number(value, |_| 0.0);
    }
    true
}

/// Linear interpolation inside the first segment whose upper end reaches `dist`.
fn interpolate(ramp: &[(f64, f64)], dist: f64) -> f64 {
    ramp.windows(2).find(|w| dist <= w[1].0).map_or(1.0, |w| {
        w[0].1 + (w[1].1 - w[0].1) * (dist - w[0].0) / (w[1].0 - w[0].0)
    })
}
