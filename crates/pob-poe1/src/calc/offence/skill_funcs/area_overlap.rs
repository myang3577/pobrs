//! Skills whose areas can hit the same enemy several times.

use super::SkillFunc;
use crate::calc::modlib::modifier;

const PROJECTILE_DISTANCE_CAP: f64 = 150.0;

/// Chance that an area of `damage_radius` hits the enemy when its center is at a random point in
/// `spread_radius`. Coordinates are integers, and areas that only touch do not hit.
pub(super) fn circle_overlap(enemy_radius: f64, damage_radius: f64, spread_radius: f64) -> f64 {
    let hitting = damage_radius + enemy_radius - 1.0;
    (hitting * hitting / (spread_radius * spread_radius)).min(1.0)
}

/// Applies the rule of the skill. Returns false for a skill without such a rule.
pub(super) fn apply(func: &mut SkillFunc<'_, '_>) -> bool {
    match func.id() {
        "MoltenStrike" => molten_strike(func, false),
        "MoltenStrikeAltX" => molten_strike(func, true),
        "BallLightning" => ball_lightning(func),
        "BallLightningAltX" if func.part() >= 2 => ball_lightning_strikes(func, true),
        "BallLightningAltY" => ball_lightning_strikes(func, false),
        _ => return false,
    }
    true
}

fn molten_strike(func: &mut SkillFunc<'_, '_>, zenith: bool) {
    let part = func.part();
    if part == 1 {
        return;
    }
    let inner = func.out.stat("AreaOfEffectRadiusSecondary");
    let hit_range = func.enemy_radius() + func.out.stat("AreaOfEffectRadius") - inner;
    let landing_range = func.out.stat("AreaOfEffectRadiusTertiary") - inner;
    let overlap = (hit_range / landing_range).min(1.0);
    func.out.set("OverlapChance", overlap * 100.0);
    let balls = func.out.stat("ProjectileCount");
    let multiplier = match part {
        3 => overlap * balls,
        5 if zenith => overlap * balls,
        6 if zenith => {
            let fifth = 1.0 + func.data("FifthStrikeDamage") / 100.0;
            let fifth_balls = balls + func.data("FifthStrikeProjectiles");
            0.8 * overlap * balls + 0.2 * fifth * overlap * fifth_balls
        }
        _ => 1.0,
    };
    if (multiplier - 1.0).abs() > f64::EPSILON {
        func.scale_shown_dps(multiplier);
    }
}

fn ball_lightning(func: &mut SkillFunc<'_, '_>) {
    if func.part() != 2 {
        return;
    }
    let interval = func.data("strikeInterval");
    let max_strikes = (func.data("duration") / interval).floor();
    let per_strike =
        func.data("projectileSpeed") * modifier(func.db, func.cfg, &["ProjectileSpeed"]) * interval;
    let base_radius = func.out.stat("AreaOfEffectRadius");
    let radius = base_radius + func.enemy_radius();
    let distance = func.cfg.distance.unwrap_or(base_radius);
    // A strike happens at the end of an interval, so the first one has index 1.
    let first = ((distance - radius) / per_strike).ceil().max(1.0);
    let last = ((distance + radius).min(PROJECTILE_DISTANCE_CAP) / per_strike).floor();
    let strikes = (last + 1.0 - first).min(max_strikes).max(0.0);
    func.out.set("NormalHitsPerCast", strikes);
    if (strikes - 1.0).abs() > f64::EPSILON {
        func.scale_shown_dps(strikes);
    }
}

fn ball_lightning_strikes(func: &mut SkillFunc<'_, '_>, hide_single: bool) {
    let strikes = (func.data("duration") / func.data("strikeInterval")).floor();
    if !hide_single || (strikes - 1.0).abs() > f64::EPSILON {
        func.scale_shown_dps(strikes);
    }
    func.out.set("NormalHitsPerCast", strikes);
}
