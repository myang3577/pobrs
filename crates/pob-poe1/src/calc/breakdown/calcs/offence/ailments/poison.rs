//! Poison (`CalcOffence.lua:4735-5038`).

use pob_core::breakdown::lua_format::{f, g, ne, num};
use pob_core::breakdown::{Breakdowns, MultiChain};

use super::AilmentDps;

/// The steps of the number of poisons on the enemy.
pub(in crate::calc) struct PoisonStacks {
    pub duration: f64,
    /// Chance of a hit to poison, from 0 to 1.
    pub chance: f64,
    pub hit_chance: f64,
    /// Number of poisons of a poisoning hit.
    pub per_hit: f64,
    /// Hits per second.
    pub hits: f64,
    pub dps_multiplier: f64,
    pub stack_multiplier: f64,
    pub quantity: f64,
    pub stacks: f64,
    /// Whether the enemy counts as not poisoned.
    pub non_poisoned: bool,
    /// The stack limit, and the number of stacks without it when it applies.
    pub limit: Option<(f64, Option<f64>)>,
}

/// `breakdown.PoisonStacks`.
pub(in crate::calc) fn stacks(b: &mut Breakdowns, steps: &PoisonStacks) {
    let mut lines = Vec::new();
    let factor = |text: &str, value: f64, places: Option<usize>| {
        let shown = places.map_or_else(|| g(value), |places| f(value, places));
        (format!("{shown} ^8({text})"), value)
    };
    let factors = [
        factor("poison chance", steps.chance, Some(2)),
        factor("hit chance", steps.hit_chance / 100.0, Some(2)),
        factor("avg. # of poisons inflicted", steps.per_hit, Some(2)),
        factor("hits per second", steps.hits, Some(2)),
        factor("dps multiplier for this skill", steps.dps_multiplier, None),
        factor(
            "stack multiplier for this skill",
            steps.stack_multiplier,
            None,
        ),
        factor("quantity multiplier for this skill", steps.quantity, None),
    ];
    let base = format!("{}s ^8(poison duration)", f(steps.duration, 2));
    MultiChain {
        factors: factors.to_vec(),
        ..MultiChain::new(Some((base, steps.duration)))
    }
    .total(format!("= {}", f(steps.stacks, 2)))
    .write(&mut lines);
    if steps.non_poisoned {
        lines.push("Assuming 'non-Poisoned' Enemy".to_owned());
        if steps.stacks < steps.per_hit {
            lines.push("^8(time between hits is longer than poison duration)".to_owned());
        } else {
            lines.push(format!(
                "^8(affected by poison stack limit of: {})",
                num(steps.per_hit)
            ));
        }
    } else if let Some((limit, uncapped)) = steps.limit.filter(|(limit, _)| steps.stacks >= *limit)
    {
        lines.push(format!(
            "^8(affected by poison stack limit of: {})",
            num(limit)
        ));
        if let Some(uncapped) = uncapped {
            lines.push(format!("^8(uncapped poison stacks: {})", f(uncapped, 2)));
        }
    }
    b.set("PoisonStacks", lines);
}

/// The base damage per second of poison and its damage per second, after the source damage of
/// `breakdown.PoisonDPS` of a pass.
pub(in crate::calc) fn dps(b: &mut Breakdowns, ruthless: f64, dps: &AilmentDps) {
    let lines = &mut b.entry("PoisonDPS").lines;
    if ne(ruthless, 1.0) {
        lines.push(format!(
            "x {} ^8(ruthless blow effect modifier)",
            f(ruthless, 2)
        ));
    }
    lines.push("x 0.30 ^8(poison deals 30% per second)".to_owned());
    lines.push(format!("= {}", f(dps.base, 1)));
    super::dps_lines(lines, "Poison DPS:", dps);
}

/// `breakdown.TotalPoisonDPS`: the damage of one poison times the number of poisons, with the
/// uncapped and capped total.
pub(in crate::calc) fn total(b: &mut Breakdowns, (single, stacks): (f64, f64), total: (f64, f64)) {
    let mut lines = vec![
        format!("{} ^8single poison damage per second", f(single, 1)),
        format!("x {} ^8(poison stacks)", f(stacks, 2)),
    ];
    pob_core::breakdown::ailment::capped_dps(&mut lines, "Poison", total.0, total.1);
    b.set("TotalPoisonDPS", lines);
}
