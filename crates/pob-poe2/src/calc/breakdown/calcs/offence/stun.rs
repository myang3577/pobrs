//! Stun and knockback of the enemy (`CalcOffence.lua:6165-6244`).

use pob_core::breakdown::lua_format::{f, ne};
use pob_core::breakdown::{Breakdowns, CalcBreakdown};

/// The parts of the stun duration of the enemy.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::calc) struct StunDuration {
    /// Base duration.
    pub base: f64,
    /// Increased stun duration, and increased stun duration of critical hits.
    pub inc: (f64, f64),
    /// More stun duration.
    pub more: f64,
    /// Chance to double the stun duration.
    pub double_chance: f64,
    /// Increased stun recovery of the enemy.
    pub recovery: f64,
    /// Critical hit chance of the hits.
    pub crit_chance: f64,
    /// Average, least, and most stun duration.
    pub duration: f64,
    pub range: (f64, f64),
    /// Action speed of the enemy.
    pub enemy_action_speed: f64,
}

/// `breakdown.EnemyStunDuration`.
pub(in crate::calc) fn enemy_stun_duration(b: &mut Breakdowns, name: &str, stun: &StunDuration) {
    if !ne(stun.duration, stun.base) {
        return;
    }
    let (inc, inc_crit) = stun.inc;
    let mut lines = vec![format!("{}s ^8(base duration)", f(stun.base, 2))];
    if inc != 0.0 || (inc_crit != 0.0 && stun.crit_chance != 0.0) {
        let increased = 1.0 + (inc + inc_crit * stun.crit_chance / 100.0) / 100.0;
        lines.push(format!(
            "x {} ^8(increased/reduced stun duration)",
            f(increased, 2)
        ));
    }
    if ne(stun.more, 1.0) {
        lines.push(format!("x {} ^8(more/less stun duration)", f(stun.more, 2)));
    }
    if stun.double_chance != 0.0 {
        lines.push(format!(
            "x {} ^8(chance to double stun duration)",
            f(1.0 + stun.double_chance / 100.0, 2)
        ));
    }
    if stun.recovery != 0.0 {
        lines.push(format!(
            "/ {} ^8(increased/reduced enemy stun recovery)",
            f(1.0 + stun.recovery / 100.0, 2)
        ));
    }
    lines.push(format!("= {}s", f(stun.duration, 2)));
    let (min, max) = stun.range;
    let range = |scale: f64| {
        format!(
            "(minimum: {}s, maximum: {}s)",
            f(min / scale, 2),
            f(max / scale, 2)
        )
    };
    if ne(min, max) {
        lines.push(range(1.0));
    }
    let speed = stun.enemy_action_speed;
    if ne(speed, 1.0) {
        lines.push(format!("/ {} ^8(enemy action speed)", f(speed, 2)));
        lines.push(format!(
            "= {}s (note that for effects that care about duration this is ignored)",
            f(stun.duration / speed, 2)
        ));
        if ne(min, max) {
            lines.push(range(speed));
        }
    }
    b.set(name, lines);
}

/// `breakdown.KnockbackDistance`: the picture of the knockback distance.
pub(in crate::calc) fn knockback_distance(b: &mut Breakdowns, name: &str, distance: f64) {
    b.set_breakdown(
        name,
        CalcBreakdown {
            radius: Some(distance),
            ..CalcBreakdown::default()
        },
    );
}
