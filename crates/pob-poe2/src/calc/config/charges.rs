//! Charge outputs (`doActorCharges` in `CalcPerform.lua`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType, ModValue};

use super::super::output::CalcOutput;
use super::super::setup::Env;

/// Charges whose count the config sets.
const CONFIG_CHARGES: [&str; 3] = ["Power", "Frenzy", "Endurance"];
/// Charges that a `Use<Name>Charges` flag turns on at their maximum.
const FLAGGED: [&str; 2] = ["Siphoning", "Challenger"];

struct Charges<'a> {
    env: &'a Env,
    cfg: EvalConfig,
}

impl Charges<'_> {
    fn base(&self, name: &str) -> f64 {
        self.env.db.sum(ModType::Base, &[name], &self.cfg)
    }

    fn flag(&self, name: &str) -> bool {
        self.env.db.flag(&[name], &self.cfg)
    }

    fn overridden(&self, name: &str) -> Option<f64> {
        match self.env.db.override_val(&[name], &self.cfg) {
            Some(ModValue::Number(n)) => Some(n),
            _ => None,
        }
    }

    /// `calcLib.mod` of the two names.
    fn modifier(&self, names: &[&str]) -> f64 {
        (1.0 + self.env.db.sum(ModType::Inc, names, &self.cfg) / 100.0)
            * self.env.db.more(names, &self.cfg)
    }

    /// Minimum of a converted charge kind that copies the minimum of its source kind.
    fn converted_min(&self, kind: &str, source: &str, source_min: f64, source_max: f64) -> f64 {
        if !self.flag(&format!("Minimum{source}ChargesEqualsMinimum{kind}Charges")) {
            return 0.0;
        }
        if self.flag(&format!("Minimum{source}ChargesIsMaximum{source}Charges")) {
            source_max
        } else {
            source_min
        }
        .max(0.0)
    }

    fn converted_max(&self, kind: &str, source: &str, source_max: f64) -> f64 {
        if self.flag(&format!("Maximum{source}ChargesEqualsMaximum{kind}Charges")) {
            source_max.max(0.0)
        } else {
            0.0
        }
    }
}

/// Writes the maximum, minimum and duration of the power, frenzy and endurance charges. Returns
/// `[(min, max)]` for each of them.
fn limits(ch: &Charges, out: &mut CalcOutput) -> [(f64, f64); 3] {
    let duration = ch.base("ChargeDuration");
    let power_max = ch
        .overridden("PowerChargesMax")
        .unwrap_or_else(|| ch.base("PowerChargesMax").max(0.0));
    let frenzy_max = ch.overridden("FrenzyChargesMax").unwrap_or_else(|| {
        if ch.flag("MaximumFrenzyChargesIsMaximumPowerCharges") {
            power_max
        } else {
            ch.base("FrenzyChargesMax")
        }
        .max(0.0)
    });
    let endurance_max = ch.overridden("EnduranceChargesMax").unwrap_or_else(|| {
        if ch.flag("MaximumEnduranceChargesIsMaximumFrenzyCharges") {
            frenzy_max
        } else {
            ch.base("EnduranceChargesMax")
        }
        .max(0.0)
    });
    let maxima = [power_max, frenzy_max, endurance_max];
    let mut result = [(0.0, 0.0); 3];
    for (idx, kind) in CONFIG_CHARGES.iter().enumerate() {
        let max = maxima[idx];
        let min = if ch.flag(&format!("Minimum{kind}ChargesIsMaximum{kind}Charges")) {
            max
        } else {
            ch.base(&format!("{kind}ChargesMin")).max(0.0)
        };
        out.set(&format!("{kind}ChargesMin"), min);
        out.set(&format!("{kind}ChargesMax"), max);
        out.set(
            &format!("{kind}ChargesDuration"),
            (duration * ch.modifier(&[&format!("{kind}ChargesDuration"), "ChargeDuration"]))
                .floor(),
        );
        result[idx] = (min, max);
    }
    result
}

/// Writes the outputs of the charge kinds that convert from another kind or only have a maximum.
fn other_limits(ch: &Charges, out: &mut CalcOutput, limits: [(f64, f64); 3]) {
    for (kind, source, (min, max)) in [
        ("Brutal", "Endurance", limits[2]),
        ("Absorption", "Power", limits[0]),
        ("Affliction", "Frenzy", limits[1]),
    ] {
        out.set(
            &format!("{kind}ChargesMin"),
            ch.converted_min(kind, source, min, max),
        );
        out.set(
            &format!("{kind}ChargesMax"),
            ch.converted_max(kind, source, max),
        );
    }
    for name in [
        "SiphoningChargesMax",
        "ChallengerChargesMax",
        "BlitzChargesMax",
        "InspirationChargesMax",
        "CrabBarriersMax",
        "BloodChargesMax",
        "SpiritChargesMax",
    ] {
        out.set(name, ch.base(name).max(0.0));
    }
}

/// Writes the current counts of the charges that are not set by the config.
fn other_counts(ch: &Charges, out: &mut CalcOutput) {
    let max = |kind: &str, out: &CalcOutput| out.number(&format!("{kind}Max")).unwrap_or(0.0);
    for kind in &FLAGGED {
        let name = format!("{kind}Charges");
        let count = if ch.flag(&format!("Use{name}")) {
            ch.overridden(&name).unwrap_or_else(|| max(&name, out))
        } else {
            0.0
        };
        out.set(&name, count);
    }
    let blitz = if ch.flag("UseBlitzCharges") {
        ch.overridden("BlitzCharges")
            .unwrap_or_else(|| max("BlitzCharges", out))
    } else {
        0.0
    };
    out.set("BlitzCharges", blitz);
    out.set(
        "InspirationCharges",
        ch.overridden("InspirationCharges")
            .unwrap_or_else(|| max("InspirationCharges", out)),
    );
    let shrouds = if ch.flag("UseGhostShrouds") {
        ch.overridden("GhostShrouds").unwrap_or(3.0)
    } else {
        0.0
    };
    out.set("GhostShrouds", shrouds);
    for (name, default) in [("BloodCharges", None), ("SpiritCharges", Some(0.0))] {
        let cap = max(name, out);
        let value = ch.overridden(name).or(default).unwrap_or(cap).min(cap);
        out.set(name, value);
    }
    let cap = max("CrabBarriers", out);
    out.set(
        "CrabBarriers",
        ch.overridden("CrabBarriers").unwrap_or(cap).min(cap),
    );
    for kind in ["Brutal", "Absorption", "Affliction"] {
        out.set(&format!("{kind}Charges"), 0.0);
    }
}

/// Writes the power, frenzy and endurance counts and their removable counts.
fn config_counts(ch: &Charges, out: &mut CalcOutput, limits: [(f64, f64); 3]) {
    let mut total = 0.0;
    let mut removable_total = 0.0;
    for (kind, (min, max)) in CONFIG_CHARGES.iter().zip(limits) {
        let stat = ch
            .env
            .db
            .state
            .stats
            .get(&format!("{kind}Charges"))
            .copied()
            .unwrap_or(0.0);
        let count = if ch.flag(&format!("HaveMaximum{kind}Charges")) {
            max
        } else {
            stat.max(min.min(max))
        };
        let mut removable = (count - min).max(0.0);
        if *kind == "Power" && removable > 0.0 {
            removable += ch.base("Multiplier:ExtraConsumablePowerCharges");
        }
        out.set(&format!("{kind}Charges"), count);
        out.set(&format!("Removable{kind}Charges"), removable);
        total += count;
        removable_total += removable;
    }
    out.set("TotalCharges", total);
    out.set("RemovableTotalCharges", removable_total);
}

/// Writes the rage outputs when the player can gain rage.
fn rage(env: &Env, out: &mut CalcOutput) {
    let state = &env.db.state;
    if let (Some(stacks), Some(max)) = (
        state.multipliers.get("Rage"),
        state.stats.get("MaximumRage"),
    ) {
        out.set("Rage", *stacks);
        out.set("MaximumRage", *max);
        out.set(
            "RageEffect",
            state.multipliers.get("RageEffect").copied().unwrap_or(0.0),
        );
    }
}

/// Writes every charge output of upstream `doActorCharges`, and rage.
pub(in crate::calc) fn emit_charges(env: &Env, out: &mut CalcOutput) {
    let ch = Charges {
        env,
        cfg: EvalConfig::default(),
    };
    let limits = limits(&ch, out);
    other_limits(&ch, out, limits);
    other_counts(&ch, out);
    config_counts(&ch, out, limits);
    rage(env, out);
}
