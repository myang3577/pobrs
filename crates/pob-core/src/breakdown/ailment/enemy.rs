//! The mitigation of damage over time by the enemy and the duration of a debuff on the enemy.

use super::super::MultiChain;
use super::super::lua_format::{d, f, ne};

/// The enemy mitigation of damage over time (`breakdown.effMult` with resistance and without
/// penetration).
#[derive(Debug, Clone, Copy)]
pub struct DotMitigation<'a> {
    /// Whether the damage is physical.
    pub physical: bool,
    /// Resistance or physical damage reduction of the enemy.
    pub resist: f64,
    /// Increased damage taken.
    pub taken_inc: f64,
    /// More damage taken.
    pub taken_more: f64,
    /// Effective DPS modifier.
    pub mult: f64,
    /// The resistance that applies instead of the one of the damage type (`sourceRes`).
    pub source: Option<&'a str>,
}

/// `breakdown.effMult(damageType, resist, 0, takenInc, effMult, takenMore, sourceRes, true)`.
#[must_use]
pub fn dot_eff_mult(m: &DotMitigation<'_>) -> Vec<String> {
    let form = if m.physical {
        "physical damage reduction"
    } else {
        "resistance"
    };
    let mut out = Vec::new();
    if let Some(source) = m.source {
        out.push(format!("Enemy {form}: {}% ^8({source})", d(m.resist)));
    } else if m.resist != 0.0 {
        out.push(format!("Enemy {form}: {}%", d(m.resist)));
    }
    let resist = 1.0 - m.resist / 100.0;
    let taken = 1.0 + m.taken_inc / 100.0;
    MultiChain::default()
        .label("Effective DPS modifier:")
        .factor(format!("{} ^8({form})", f(resist, 2)), resist)
        .factor(
            format!("{} ^8(increased/reduced damage taken)", f(taken, 2)),
            taken,
        )
        .factor(
            format!("{} ^8(more/less damage taken)", f(m.taken_more, 2)),
            m.taken_more,
        )
        .total(format!("= {}", f(m.mult, 3)))
        .write(&mut out);
    out
}

/// The lines of a duration of a debuff on the enemy: its base, its factors, and the total.
///
/// Each factor is `(operator and value text, value)`, and shows when the value is not 1.
#[must_use]
pub fn duration_lines(base: f64, factors: &[(String, f64)], total: f64) -> Vec<String> {
    let mut lines = vec![format!("{}s ^8(base duration)", f(base, 2))];
    lines.extend(
        factors
            .iter()
            .filter(|(_, value)| ne(*value, 1.0))
            .map(|(text, _)| text.clone()),
    );
    lines.push(format!("= {}s", f(total, 2)));
    lines
}
