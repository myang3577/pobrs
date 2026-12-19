//! Ignite and the burning ground of ignites (`CalcOffence.lua:5040-5380`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::{d, f, g, ne};

use super::{AilmentDps, CUSTOM, Derivation, DerivationWords, RollWords};

/// How the ignites of a hit last, in the ratio of the ignites on the enemy.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc) enum IgniteUses {
    /// The skill triggers when the player dies.
    OnDeath,
    /// Duration, cooldown, and time of a use.
    Cooldown(f64, f64, f64),
    /// Duration and time of an attack.
    Speed(f64, f64),
    /// The skill has no speed.
    Once,
}

/// The steps of the ratio of the ignites on the enemy to the maximum number of ignites.
pub(in crate::calc) struct IgniteStacks {
    /// Override of the number of ignites.
    pub overridden: Option<f64>,
    pub hit_chance: f64,
    /// Chance of a hit to ignite, from 0 to 1.
    pub chance: f64,
    pub uses: IgniteUses,
    pub dps_multiplier: f64,
    pub max_stacks: f64,
    /// Number of ignites on the enemy.
    pub stacks: f64,
    /// `IgniteStackPotential`.
    pub potential: f64,
    /// Average roll of the strongest ignite.
    pub roll: f64,
}

/// `breakdown.IgniteStackPotential` and `breakdown.IgniteRollAverage`.
pub(in crate::calc) fn stacks(b: &mut Breakdowns, steps: &IgniteStacks) {
    let mut lines = vec![
        format!("{CUSTOM}NOTE: Calculation uses a Weighted Avg formula"),
        String::new(),
    ];
    if let Some(overridden) = steps.overridden {
        if ne(steps.max_stacks, 1.0) {
            lines.push(format!(
                "= {} / {} ^8(stack potential override / max ignite stacks)",
                d(overridden),
                d(steps.max_stacks)
            ));
            lines.push(format!("= {} ^8(stack potential)", g(steps.potential)));
        } else {
            lines.push(format!(
                "= {} ^8(stack potential override)",
                g(steps.potential)
            ));
        }
    } else {
        lines.push(format!(
            "{} ^8(chance to hit)",
            f(steps.hit_chance / 100.0, 2)
        ));
        lines.push(format!("* {} ^8(chance to ignite)", f(steps.chance, 2)));
        match steps.uses {
            IgniteUses::OnDeath => lines.push("* 1 ^8Cast on Death override".to_owned()),
            IgniteUses::Cooldown(duration, cooldown, time) => lines.push(format!(
                "* ({} / max({}, {}) ^8(Ignite Duration / max(Cooldown, Cast Time))",
                f(duration, 2),
                f(cooldown, 2),
                f(time, 2)
            )),
            IgniteUses::Speed(duration, time) => lines.push(format!(
                "* ({} / {}) ^8(Ignite Duration / Attack Time)",
                f(duration, 2),
                f(time, 2)
            )),
            IgniteUses::Once => {}
        }
        if ne(steps.dps_multiplier, 1.0) {
            lines.push(format!(
                "* {} ^8(DPS multiplier for this skill)",
                g(steps.dps_multiplier)
            ));
        }
        lines.push(format!(
            "/ {} ^8(max number of stacks)",
            d(steps.max_stacks)
        ));
        lines.push(format!("= {}", f(steps.potential, 2)));
    }
    b.set("IgniteStackPotential", lines);
    let words = RollWords {
        one: "an ignite",
        strongest: "Ignite",
        title: "Ignite",
        many: "ignites",
    };
    super::roll_average(b, &words, (steps.stacks, steps.max_stacks), steps.roll);
}

/// `breakdown.IgniteDPS` of the skill: the source damage of hits and of critical strikes.
pub(in crate::calc) fn derivation(b: &mut Breakdowns, steps: &Derivation) {
    let words = DerivationWords {
        sources: "min combined sources + (max combined sources - min combined sources) * \
                  average ignite roll",
        name: "Ignite",
        hit_places: 2,
    };
    b.set("IgniteDPS", super::derivation(&words, steps));
}

/// The base damage per second of ignite and its damage per second, after the source damage of
/// `breakdown.IgniteDPS` of a pass.
pub(in crate::calc) fn dps(b: &mut Breakdowns, ruthless: f64, dps: &AilmentDps) {
    let lines = &mut b.entry("IgniteDPS").lines;
    if ne(ruthless, 1.0) {
        lines.push(format!(
            "x {} ^8(ruthless blow effect modifier)",
            f(ruthless, 2)
        ));
    }
    lines.push("x 0.9 ^8(ignite deals 90% per second)".to_owned());
    lines.push(format!("= {}", f(dps.base, 1)));
    super::dps_lines(lines, "Average Ignite DPS:", dps);
}

/// `breakdown.BurningGroundDPS` of ignites: the damage per second of an ignite, its share, and
/// the effective DPS modifier of fire.
pub(in crate::calc) fn burning_ground(
    b: &mut Breakdowns,
    (ignite, percent): (f64, f64),
    eff_mult: f64,
    dps: f64,
) {
    b.set(
        "BurningGroundDPS",
        vec![
            format!("{} ^8(ignite damage per second)", f(ignite, 1)),
            format!("* {}% ^8(percent as burning ground)", f(percent, 1)),
            format!("* {} ^8(effective DPS modifier)", f(eff_mult, 3)),
            format!("= {} ^8per second", f(dps, 1)),
        ],
    );
}
