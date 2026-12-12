//! Ailments of a skill that hits with both weapons (`combineStat`, "Combine secondary effect
//! stats" in `CalcOffence.lua`).

use crate::calc::breakdown::calcs::offence::ailments::hands::{
    self as breakdown, BestHand, ChanceHands,
};
use crate::calc::offence::ailments::HandAilments;
use crate::calc::output::Poe1CalcOutput;

/// Average of both hands. A hand without the value counts as zero.
const AVERAGE: &[&str] = &[
    "BleedChance",
    "PoisonChance",
    "IgniteChance",
    "ChillEffectMod",
    "ChillDuration",
    "ShockChance",
    "ShockDuration",
    "ShockEffectMod",
    "FreezeChance",
    "FreezeDurationMod",
    "ScorchChance",
    "ScorchEffectMod",
    "ScorchDuration",
    "BrittleChance",
    "BrittleEffectMod",
    "BrittleDuration",
    "SapChance",
    "SapEffectMod",
    "SapDuration",
    "ImpaleChance",
    "ImpaleStoredDamage",
];

/// Values that the hands share. The off hand pass replaces those of the main hand.
const SHARED: &[&str] = &[
    "BleedStacksMax",
    "BleedDuration",
    "BleedStackPotential",
    "BleedRollAverage",
    "BleedEffMult",
    "BleedStacks",
    "BleedDamage",
    "PoisonDuration",
    "PoisonEffMult",
    "PoisonStacks",
    "IgniteChancePerHit",
    "IgniteStacksMax",
    "IgniteDuration",
    "IgniteStackPotential",
    "IgniteRollAverage",
    "IgniteEffMult",
    "IgniteDamage",
    "BurningGroundDPS",
    "ImpaleStacksMax",
    "ImpaleStacks",
];

struct Hands<'a> {
    main: &'a Poe1CalcOutput,
    off: &'a Poe1CalcOutput,
    /// Whether the skill hits with both weapons at once.
    double_hits: bool,
}

impl Hands<'_> {
    fn pair(&self, stat: &str) -> (Option<f64>, Option<f64>) {
        let value = |out: &Poe1CalcOutput| out.stats.get(stat).copied();
        (value(self.main), value(self.off))
    }

    /// The `DPS` mode.
    fn dps(&self, stat: &str) -> f64 {
        let total = self.main.stat(stat) + self.off.stat(stat);
        if self.double_hits { total } else { total / 2.0 }
    }

    /// Combines the values of both hands, or takes the value of the only hand that has one.
    fn both(&self, stat: &str, combine: impl Fn(f64, f64) -> f64) -> Option<f64> {
        match self.pair(stat) {
            (Some(main), Some(off)) => Some(combine(main, off)),
            (main, off) => main.or(off),
        }
    }

    /// The value of the last hand that has one.
    fn last(&self, stat: &str) -> Option<f64> {
        let (main, off) = self.pair(stat);
        off.or(main)
    }

    /// The weights of the hands in the `CHANCE` mode, and their divisor.
    fn chance_weights(&self, chance: &str) -> ((f64, f64), f64) {
        let weight = |out: &Poe1CalcOutput| out.stat(chance) * out.stat("HitChance");
        let weights = (weight(self.main), weight(self.off));
        let divisor = if self.double_hits {
            10_000.0
        } else {
            weights.0 + weights.1
        };
        (weights, divisor)
    }

    /// The `CHANCE` mode: each hand counts as often as it inflicts the ailment.
    fn by_chance(&self, stat: &str, chance: &str) -> Option<f64> {
        let (weights, divisor) = self.chance_weights(chance);
        self.both(stat, |main, off| {
            (main * weights.0 + off * weights.1) / divisor
        })
    }

    /// The `CHANCE_AILMENT` mode: the stacks have the damage of the better hand.
    fn by_stacks(&self, stat: &str, stacks: f64, max_stacks: &str) -> Option<f64> {
        let best = (stacks / self.last(max_stacks).unwrap_or(1.0)).min(1.0);
        self.both(stat, |main, off| {
            main.max(off) * best + main.min(off) * (1.0 - best)
        })
    }

    /// The weights of the hands in the `CHANCE` mode, when both have the value.
    fn chance_hands(&self, stat: &str, chance: &str, total: f64) -> Option<ChanceHands> {
        let (Some(main), Some(off)) = self.pair(stat) else {
            return None;
        };
        let (weights, divisor) = self.chance_weights(chance);
        Some(ChanceHands {
            values: (main, off),
            weights: (weights.0 / divisor, weights.1 / divisor),
            double_hits: self.double_hits,
            total,
        })
    }

    /// The values of the hands in the `CHANCE_AILMENT` mode, or whether the main hand has the
    /// value.
    fn best_hand(
        &self,
        stat: &str,
        stacks: f64,
        max_stacks: &str,
        total: f64,
    ) -> Result<BestHand, bool> {
        let (main, off) = self.pair(stat);
        let values = main.zip(off).ok_or(main.is_some())?;
        let best = (stacks / self.last(max_stacks).unwrap_or(1.0)).min(1.0);
        Ok(BestHand {
            values,
            best,
            total,
        })
    }

    /// Values that do not depend on the kind of damage over time.
    fn set_shared(&self, out: &mut Poe1CalcOutput) {
        for stat in AVERAGE {
            out.set(
                stat,
                f64::midpoint(self.main.stat(stat), self.off.stat(stat)),
            );
        }
        for stat in SHARED {
            if let Some(value) = self.last(stat) {
                out.set(stat, value);
            }
        }
        for stat in ["PvpAverageDamage", "PvpTotalDPS"] {
            out.set(stat, 0.0);
        }
        let burning = "BurningGroundFromIgnite";
        if [self.main, self.off]
            .iter()
            .any(|hand| hand.flags.contains_key(burning))
        {
            out.set_flag(burning, true);
        }
    }
}

/// Sets a stat that a hand may have. Returns its value.
fn set(out: &mut Poe1CalcOutput, stat: &str, value: Option<f64>) -> f64 {
    if let Some(value) = value {
        out.set(stat, value);
    }
    value.unwrap_or(0.0)
}

/// The breakdowns of the values that the ailments of both hands combine into.
fn combine_breakdowns(
    hands: &Hands<'_>,
    (bleed_stacks, ignites_stack): (f64, bool),
    out: &mut Poe1CalcOutput,
) {
    let total = |out: &Poe1CalcOutput, stat: &str| out.stats.get(stat).copied().unwrap_or(0.0);
    let bleed = hands.best_hand(
        "BleedDPS",
        bleed_stacks,
        "BleedStacksMax",
        total(out, "BleedDPS"),
    );
    let ignite = hands.best_hand("IgniteDPS", 1.0, "IgniteStacksMax", total(out, "IgniteDPS"));
    let mut chances = Vec::new();
    for (stat, chance, shown) in [
        ("PoisonDPS", "PoisonChance", true),
        ("PoisonDamage", "PoisonChance", true),
        ("IgniteDamage", "IgniteChance", ignites_stack),
        ("ImpaleModifier", "ImpaleChance", true),
    ] {
        if let Some(both) = hands
            .chance_hands(stat, chance, total(out, stat))
            .filter(|_| shown)
        {
            chances.push((stat, both));
        }
    }
    let Some(b) = out.breakdown() else {
        return;
    };
    breakdown::chance_ailment(b, "BleedDPS", bleed);
    breakdown::chance_ailment(b, "IgniteDPS", ignite);
    for (stat, both) in chances {
        breakdown::chance(b, stat, &both);
    }
}

/// Combines the ailments of both hands into the outputs of the skill.
pub(in crate::calc::offence) fn combine(
    (main, main_ailments): (&Poe1CalcOutput, HandAilments),
    (off, off_ailments): (&Poe1CalcOutput, HandAilments),
    double_hits: bool,
    (show_average, ignites_stack): (bool, bool),
    out: &mut Poe1CalcOutput,
) -> HandAilments {
    let hands = Hands {
        main,
        off,
        double_hits,
    };
    hands.set_shared(out);
    let bleed_stacks = hands.last("BleedStacks").unwrap_or(1.0);
    let bleed = hands.by_stacks("BleedDPS", bleed_stacks, "BleedStacksMax");
    let bleed_dps = set(out, "BleedDPS", bleed);
    for stat in ["PoisonDPS", "PoisonDamage"] {
        set(out, stat, hands.by_chance(stat, "PoisonChance"));
    }
    let total_poison_dps = hands.dps("TotalPoisonDPS");
    out.set("TotalPoisonDPS", total_poison_dps);
    let poison = if show_average {
        "TotalPoisonAverageDamage"
    } else {
        "TotalPoisonStacks"
    };
    out.set(poison, hands.dps(poison));
    // Upstream never sets `IgniteStacks`, so the number of ignites counts as one.
    let ignite = hands.by_stacks("IgniteDPS", 1.0, "IgniteStacksMax");
    let ignite_dps = set(out, "IgniteDPS", ignite);
    if ignites_stack {
        let damage = hands.by_chance("IgniteDamage", "IgniteChance");
        set(out, "IgniteDamage", damage);
        for stat in ["IgniteStacksMax", "TotalIgniteDPS"] {
            out.set(stat, hands.dps(stat));
        }
    }
    let impale = hands.by_chance("ImpaleModifier", "ImpaleChance");
    set(out, "ImpaleModifier", impale);
    if out.breakdown().is_some() {
        let ailments = (bleed_stacks, ignites_stack);
        combine_breakdowns(&hands, ailments, out);
    }
    let impale_hit = if double_hits {
        main_ailments.impale_hit + off_ailments.impale_hit
    } else {
        super::impale_hit_damage(out)
    };
    HandAilments {
        bleed_dps,
        ignite_dps,
        total_poison_dps,
        impale_hit,
        impale_hands: double_hits.then(|| [super::impale_hand(main), super::impale_hand(off)]),
    }
}
