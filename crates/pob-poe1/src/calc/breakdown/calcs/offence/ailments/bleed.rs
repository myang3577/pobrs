//! Bleeding (`CalcOffence.lua:4462-4733`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::{d, f, g, ne};

use super::{AilmentDps, CUSTOM, Derivation, DerivationWords, RollWords};

/// The steps of the ratio of the bleeds on the enemy to the maximum number of bleeds.
pub(in crate::calc) struct BleedStacks {
    /// Override of the ratio.
    pub overridden: Option<f64>,
    pub hit_chance: f64,
    /// Chance of a hit to bleed, from 0 to 1.
    pub chance: f64,
    /// Duration of a bleed, and the time of an attack, when the skill has a speed.
    pub duration: Option<(f64, f64)>,
    pub dps_multiplier: f64,
    /// Number of totems that use the skill.
    pub totems: Option<f64>,
    pub max_stacks: f64,
    /// Number of bleeds on the enemy.
    pub stacks: f64,
    /// `BleedStackPotential`.
    pub potential: f64,
    /// Average roll of the strongest bleed.
    pub roll: f64,
}

/// `breakdown.BleedStackPotential` and `breakdown.BleedRollAverage`.
pub(in crate::calc) fn stacks(b: &mut Breakdowns, steps: &BleedStacks) {
    let mut lines = vec!["Ratio of bleed stacks to maximum active bleeds:".to_owned()];
    if let Some(overridden) = steps.overridden {
        lines.push(format!("= {} ^8(stack potential override)", g(overridden)));
    } else {
        lines.push(format!(
            "{} ^8(chance to hit)",
            f(steps.hit_chance / 100.0, 2)
        ));
        lines.push(format!("* {} ^8(chance to bleed)", f(steps.chance, 2)));
        if let Some((duration, time)) = steps.duration {
            lines.push(format!(
                "* ({} / {}) ^8(Bleed duration / Attack Time)",
                f(duration, 2),
                f(time, 2)
            ));
        }
        if ne(steps.dps_multiplier, 1.0) {
            lines.push(format!(
                "* {} ^8(DPS multiplier for this skill)",
                g(steps.dps_multiplier)
            ));
        }
        if let Some(totems) = steps.totems {
            lines.push(format!("* {} ^8(active number of Totems)", d(totems)));
        }
        lines.push(format!(
            "/ {} ^8(max number of stacks)",
            d(steps.max_stacks)
        ));
        lines.push(format!("= {}", f(steps.potential, 2)));
    }
    b.set("BleedStackPotential", lines);
    let words = RollWords {
        one: "a Bleed",
        strongest: "bleed",
        title: "Bleed",
        many: "bleeds",
    };
    super::roll_average(b, &words, (steps.stacks, steps.max_stacks), steps.roll);
}

/// `breakdown.BleedDPS` of the skill: the source damage of hits and of critical strikes.
pub(in crate::calc) fn derivation(b: &mut Breakdowns, steps: &Derivation) {
    let words = DerivationWords {
        sources: "min source phys + (max source phys - min source phys) * average bleed roll",
        name: "Bleed",
        hit_places: 0,
    };
    b.set("BleedDPS", super::derivation(&words, steps));
}

/// The note that starts `breakdown.BleedDPS` of a pass.
pub(in crate::calc) fn note(b: &mut Breakdowns) {
    b.set(
        "BleedDPS",
        vec![format!(
            "{CUSTOM}NOTE: Calculation uses new Weighted Avg formula for critical hits"
        )],
    );
}

/// Multipliers of the base damage of an ailment.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc) struct AilmentEffects {
    pub ruthless: f64,
    pub fist_of_war: f64,
    pub warcry: f64,
}

/// The base damage per second of bleeding and its damage per second, after the source damage of
/// `breakdown.BleedDPS` of a pass.
pub(in crate::calc) fn dps(
    b: &mut Breakdowns,
    percent: f64,
    effects: AilmentEffects,
    dps: &AilmentDps,
) {
    let lines = &mut b.entry("BleedDPS").lines;
    lines.push(format!(
        "x {} ^8(bleed deals {}% per second)",
        f(percent / 100.0, 2),
        d(percent)
    ));
    if ne(dps.effect_mod, 1.0) {
        lines.push(format!(
            "x {} ^8(ailment effect modifier)",
            f(dps.effect_mod, 2)
        ));
    }
    if ne(effects.ruthless, 1.0) {
        lines.push(format!(
            "x {} ^8(ruthless blow effect modifier)",
            f(effects.ruthless, 2)
        ));
    }
    if ne(effects.fist_of_war, 1.0) {
        lines.push(format!(
            "x {} ^8(fist of war effect modifier)",
            f(effects.fist_of_war, 2)
        ));
    }
    if effects.warcry > 1.0 {
        lines.push(format!(
            "x {} ^8(combined ailment warcry effect modifier)",
            f(effects.warcry, 2)
        ));
    }
    lines.push(format!("= {}", f(dps.base, 1)));
    super::dps_lines(lines, "Total Bleed DPS:", dps);
}
