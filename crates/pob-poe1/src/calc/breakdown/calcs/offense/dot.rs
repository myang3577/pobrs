//! Damage over time of the skill itself and Decay (`CalcOffence.lua:5749-5965`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::{f, g, ne};

/// `breakdown[damageType.."Dot"]` or `breakdown.DecayDPS` (`breakdown.dot`): the base damage per
/// second, the increased, more, and `DoT` multiplier modifiers in percent and as a factor, the
/// aura effect, the effective DPS modifier, and the total.
pub(in crate::calc) fn dot(
    b: &mut Breakdowns,
    name: &str,
    (base, inc, more, mult): (f64, f64, f64, f64),
    (aura, eff_mult): (f64, f64),
    total: f64,
) {
    let mut lines = Vec::new();
    pob_core::breakdown::dot(base, (inc, more, mult), [1.0, aura, eff_mult], total)
        .write(&mut lines);
    b.set(name, lines);
}

/// The steps of the damage over time of the instances of a skill that stack.
pub(in crate::calc) struct TotalDot {
    /// Damage per second of one instance.
    pub instance: f64,
    /// Uses per second.
    pub speed: f64,
    pub duration: f64,
    pub dps_multiplier: f64,
    pub quantity: f64,
    pub total: f64,
}

/// `breakdown.TotalDot`.
pub(in crate::calc) fn total_dot(b: &mut Breakdowns, steps: &TotalDot) {
    let mut lines = vec![
        format!("{} ^8(Damage per Instance)", f(steps.instance, 1)),
        format!("x {} ^8(hits per second)", f(steps.speed, 2)),
        format!("x {} ^8(skill duration)", f(steps.duration, 2)),
    ];
    if ne(steps.dps_multiplier, 1.0) {
        lines.push(format!(
            "x {} ^8(DPS multiplier for this skill)",
            g(steps.dps_multiplier)
        ));
    }
    if steps.quantity > 1.0 {
        lines.push(format!(
            "x {} ^8(quantity multiplier for this skill)",
            g(steps.quantity)
        ));
    }
    lines.push(format!("= {}", f(steps.total, 1)));
    b.set("TotalDot", lines);
}

/// `breakdown.DecayDuration`, when debuffs expire slower or faster.
pub(in crate::calc) fn decay_duration(b: &mut Breakdowns, base: f64, (debuff, total): (f64, f64)) {
    if !ne(total, base) {
        return;
    }
    let mut lines = vec![format!("{}s ^8(base duration)", f(base, 2))];
    if ne(debuff, 1.0) {
        lines.push(format!(
            "/ {} ^8(debuff expires slower/faster)",
            f(1.0 / debuff, 2)
        ));
    }
    lines.push(format!("= {}s", f(total, 2)));
    b.set("DecayDuration", lines);
}
