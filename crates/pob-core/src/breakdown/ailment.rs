//! Ailment breakdown texts that both games make the same way (`calcAilmentDamage` and
//! `breakdown.effMult` of `CalcOffence.lua` and `CalcBreakdown.lua`).

use super::lua_format::{d, f, ne};
use super::{Breakdowns, MultiChain};

/// The chance and the source damage of one application of an ailment (`calcAilmentDamage`).
#[derive(Debug, Clone, Copy)]
pub struct AilmentApplication {
    /// Chance on a hit and on a critical hit, in percent.
    pub chances: (f64, f64),
    /// Critical hit chance of the source, in percent.
    pub crit_chance: f64,
    /// Source damage of a hit and of a critical hit.
    pub damage: (f64, f64),
    /// More multiplier of `<Ailment>AsThoughDealing`.
    pub source_mult: f64,
}

impl AilmentApplication {
    /// Chance from hits and chance from critical hits.
    #[must_use]
    pub fn chance_from(&self) -> (f64, f64) {
        let crit = self.crit_chance / 100.0;
        (self.chances.0 * (1.0 - crit), self.chances.1 * crit)
    }

    /// Chance that a hit applies the ailment.
    #[must_use]
    pub fn chance(&self) -> f64 {
        let (hit, crit) = self.chance_from();
        hit + crit
    }

    /// Base damage from hits and from critical hits.
    #[must_use]
    pub fn base_from(&self) -> (f64, f64) {
        let (hit, crit) = self.chance_from();
        let total = hit + crit;
        (self.damage.0 * hit / total, self.damage.1 * crit / total)
    }

    /// Base damage (`baseVal`), without the source multiplier.
    #[must_use]
    pub fn base(&self) -> f64 {
        let (hit, crit) = self.base_from();
        hit + crit
    }
}

/// Appends `lines` to the breakdown `name`, after an empty line when it has lines.
pub fn append(b: &mut Breakdowns, name: &str, lines: Vec<String>) {
    let entry = b.entry(name);
    if !entry.lines.is_empty() {
        entry.lines.push(String::new());
    }
    entry.lines.extend(lines);
}

/// `breakdown[ailment.."Chance"]` of `calcAilmentDamage`, after the label of the hand.
#[must_use]
pub fn chance_lines(app: &AilmentApplication, label: Option<&str>) -> Vec<String> {
    let (on_hit, on_crit) = app.chances;
    let mut lines: Vec<String> = label.map(|label| format!("{label}:")).into_iter().collect();
    lines.push(format!("Chance on Non-crit: {}%", d(on_hit)));
    lines.push(format!("Chance on Crit: {}%", d(on_crit)));
    if ne(on_hit, on_crit) {
        let crit = app.crit_chance / 100.0;
        lines.push("Combined chance:".to_owned());
        lines.push(format!(
            "{} x (1 - {}) ^8(chance from non-crits)",
            d(on_hit),
            f(crit, 4)
        ));
        lines.push(format!(
            "+ {} x {} ^8(chance from crits)",
            d(on_crit),
            f(crit, 4)
        ));
        lines.push(format!("= {}", f(app.chance(), 2)));
    }
    lines
}

/// The source damage lines of `breakdown[ailment.."DPS"]` of `calcAilmentDamage`.
///
/// `total` is the line before the total of both sources, and `crit_chance` is the critical hit
/// chance of the hit (`output.CritChance`).
#[must_use]
pub fn source_lines(app: &AilmentApplication, total: &str, crit_chance: f64) -> Vec<String> {
    let mut lines = Vec::new();
    let (hit, crit) = app.damage;
    let (base_hit, base_crit) = app.base_from();
    let mult = app.source_mult;
    let scaled = |lines: &mut Vec<String>| {
        lines.push(format!(
            "x {} ^8(inflicting as though dealing more damage)",
            f(mult, 2)
        ));
        lines.push(format!("= {}", f(app.base() * mult, 1)));
    };
    if !ne(hit, crit) || crit_chance == 0.0 {
        lines.push(total.to_owned());
        lines.push(format!("{} ^8(source damage)", f(hit, 1)));
        if mult > 1.0 {
            scaled(&mut lines);
        }
        return lines;
    }
    share_lines(&mut lines, app);
    if base_hit > 0.0 && base_crit > 0.0 {
        lines.push(total.to_owned());
        lines.push(format!("{} + {}", f(base_hit, 1), f(base_crit, 1)));
        if !ne(mult, 1.0) {
            lines.push(format!("= {}", f(app.base(), 1)));
        }
    }
    if mult > 1.0 {
        scaled(&mut lines);
    }
    lines
}

/// The source damage of hits and of critical hits, when they differ.
fn share_lines(lines: &mut Vec<String>, app: &AilmentApplication) {
    let (hit, crit) = app.damage;
    let (base_hit, base_crit) = app.base_from();
    let (from_hit, from_crit) = app.chance_from();
    let shares = [
        ("Non-crits", "non-crits", hit, base_hit, from_hit, base_crit),
        ("Crits", "crits", crit, base_crit, from_crit, base_hit),
    ];
    for (title, kind, damage, base, from, other) in shares {
        if base <= 0.0 {
            continue;
        }
        lines.push(format!("Damage from {title}:"));
        lines.push(format!("{} ^8(source damage from {kind})", f(damage, 1)));
        lines.push(format!(
            "x {} ^8(portion of instances created by {kind})",
            f(from / (from_hit + from_crit), 3)
        ));
        if !ne(app.source_mult, 1.0) || other != 0.0 {
            lines.push(format!("= {}", f(base, 1)));
        }
    }
}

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
