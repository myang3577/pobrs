//! Charge counts, limits, durations, conversions, and multipliers (`doActorCharges` in
//! `CalcPerform.lua:862-1016` and `ConfigOptions.lua:815-889`).

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType};

use super::super::output::CalcOutput;
use super::super::setup::Env;

/// Main charges: `(charge name, multiplier name, converted target)`.
const MAIN_CHARGES: [(&str, &str, &str); 3] = [
    ("Power", "PowerCharge", "Absorption"),
    ("Frenzy", "FrenzyCharge", "Affliction"),
    ("Endurance", "EnduranceCharge", "Brutal"),
];

/// Secondary charges controlled by a `Use<Name>Charges` flag.
const FLAGGED_CHARGES: [(&str, &str); 3] = [
    ("Siphoning", "SiphoningCharge"),
    ("Challenger", "ChallengerCharge"),
    ("Blitz", "BlitzCharge"),
];

/// Config flags that become flag modifiers (`ConfigOptions.lua` `use*` checks).
const USE_OPTIONS: [(&str, &str); 7] = [
    ("usePowerCharges", "Condition:UsePowerCharges"),
    ("useFrenzyCharges", "Condition:UseFrenzyCharges"),
    ("useEnduranceCharges", "Condition:UseEnduranceCharges"),
    ("useSiphoningCharges", "UseSiphoningCharges"),
    ("useChallengerCharges", "UseChallengerCharges"),
    ("useBlitzCharges", "UseBlitzCharges"),
    ("useGhostShrouds", "UseGhostShrouds"),
];

/// Config counts that become override modifiers. The flag is `true` for `countAllowZero` inputs;
/// a `count` input of zero is ignored.
const OVERRIDE_OPTIONS: [(&str, &str, bool); 11] = [
    ("overridePowerCharges", "PowerCharges", false),
    ("overrideFrenzyCharges", "FrenzyCharges", false),
    ("overrideEnduranceCharges", "EnduranceCharges", false),
    ("overrideSiphoningCharges", "SiphoningCharges", false),
    ("overrideChallengerCharges", "ChallengerCharges", false),
    ("overrideBlitzCharges", "BlitzCharges", false),
    ("overrideGhostShrouds", "GhostShrouds", false),
    ("overrideCrabBarriers", "CrabBarriers", false),
    ("overrideInspirationCharges", "InspirationCharges", true),
    ("overrideBloodCharges", "BloodCharges", true),
    ("overrideSpiritCharges", "SpiritCharges", true),
];

const SECONDARY_MAX: [&str; 7] = [
    "SiphoningChargesMax",
    "ChallengerChargesMax",
    "BlitzChargesMax",
    "InspirationChargesMax",
    "CrabBarriersMax",
    "BloodChargesMax",
    "SpiritChargesMax",
];

const MULTIPLIERS: [(&str, &str); 20] = [
    ("TotalCharges", "TotalCharges"),
    ("RemovableTotalCharges", "RemovableTotalCharges"),
    ("PowerCharge", "PowerCharges"),
    ("PowerChargeMax", "PowerChargesMax"),
    ("RemovablePowerCharge", "RemovablePowerCharges"),
    ("FrenzyCharge", "FrenzyCharges"),
    ("RemovableFrenzyCharge", "RemovableFrenzyCharges"),
    ("EnduranceCharge", "EnduranceCharges"),
    ("RemovableEnduranceCharge", "RemovableEnduranceCharges"),
    ("SiphoningCharge", "SiphoningCharges"),
    ("ChallengerCharge", "ChallengerCharges"),
    ("BlitzCharge", "BlitzCharges"),
    ("InspirationCharge", "InspirationCharges"),
    ("GhostShroud", "GhostShrouds"),
    ("CrabBarrier", "CrabBarriers"),
    ("BrutalCharge", "BrutalCharges"),
    ("AbsorptionCharge", "AbsorptionCharges"),
    ("AfflictionCharge", "AfflictionCharges"),
    ("BloodCharge", "BloodCharges"),
    ("SpiritCharge", "SpiritCharges"),
];

/// Translates `use*` and `override*` charge inputs from config into `env.db` once.
pub(super) fn add_config_mods(env: &mut Env) {
    let mut mods = Vec::new();
    for (option, name) in USE_OPTIONS {
        if env.config.flag(option) == Some(true) {
            mods.push(Mod::flag(name).with_source("Config"));
        }
    }
    for (option, name, allow_zero) in OVERRIDE_OPTIONS {
        if let Some(value) = env.config.number(option).filter(|n| n.is_finite())
            && (allow_zero || value != 0.0)
        {
            mods.push(Mod::number(name, ModType::Override, value).with_source("Config"));
        }
    }
    env.db.add_list(&mods);
}

struct Charges<'a> {
    env: &'a Env<'a>,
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
        self.env
            .db
            .override_val(&[name], &self.cfg)
            .and_then(|v| v.as_number())
    }

    /// `calcLib.mod` of the given stat names.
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

/// Writes max, min, and duration of Power, Frenzy, and Endurance charges. Returns `[(min, max)]`.
fn limits(ch: &Charges<'_>, out: &mut CalcOutput, additions: &mut Vec<Mod>) -> [(f64, f64); 3] {
    let duration = ch.base("ChargeDuration");
    let power_max = ch
        .overridden("PowerChargesMax")
        .unwrap_or_else(|| ch.base("PowerChargesMax").max(0.0));
    let frenzy_is_power = ch.flag("MaximumFrenzyChargesIsMaximumPowerCharges");
    if frenzy_is_power && ch.overridden("FrenzyChargesMax").is_none() {
        additions.push(Mod::number(
            "FrenzyChargesMax",
            ModType::Override,
            power_max,
        ));
    }
    let frenzy_max = ch.overridden("FrenzyChargesMax").unwrap_or_else(|| {
        if frenzy_is_power {
            power_max
        } else {
            ch.base("FrenzyChargesMax")
        }
        .max(0.0)
    });
    let endurance_is_frenzy = ch.flag("MaximumEnduranceChargesIsMaximumFrenzyCharges");
    if endurance_is_frenzy && ch.overridden("EnduranceChargesMax").is_none() {
        additions.push(Mod::number(
            "EnduranceChargesMax",
            ModType::Override,
            frenzy_max,
        ));
    }
    let endurance_max = ch.overridden("EnduranceChargesMax").unwrap_or_else(|| {
        if endurance_is_frenzy {
            frenzy_max
        } else {
            ch.base("EnduranceChargesMax")
        }
        .max(0.0)
    });
    let maxima = [power_max, frenzy_max, endurance_max];
    let mut result = [(0.0, 0.0); 3];
    for (idx, (kind, _, _)) in MAIN_CHARGES.iter().enumerate() {
        let max = maxima[idx];
        let min = ch.base(&format!("{kind}ChargesMin")).max(0.0);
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

/// Writes the limits of converted and secondary charge types.
fn other_limits(ch: &Charges<'_>, out: &mut CalcOutput, limits: [(f64, f64); 3]) {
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
    for name in SECONDARY_MAX {
        out.set(name, ch.base(name).max(0.0));
    }
}

/// Applies `Minimum<Kind>ChargesIsMaximum<Kind>Charges` (`CalcPerform.lua:919-927`).
fn minimum_is_maximum(ch: &Charges<'_>, out: &mut CalcOutput, limits: &mut [(f64, f64); 3]) {
    for (idx, (kind, _, _)) in MAIN_CHARGES.iter().enumerate() {
        if ch.flag(&format!("Minimum{kind}ChargesIsMaximum{kind}Charges")) {
            let max = limits[idx].1;
            limits[idx].0 = max;
            out.set(&format!("{kind}ChargesMin"), max);
        }
    }
}

/// Initializes every charge count output to `0.0` before conditional overwrites.
fn init_counts(out: &mut CalcOutput) {
    for (kind, _, converted) in MAIN_CHARGES {
        out.set(&format!("{kind}Charges"), 0.0);
        out.set(&format!("{converted}Charges"), 0.0);
    }
    for name in [
        "SiphoningCharges",
        "ChallengerCharges",
        "BlitzCharges",
        "InspirationCharges",
        "GhostShrouds",
        "BloodCharges",
        "SpiritCharges",
        "CrabBarriers",
    ] {
        out.set(name, 0.0);
    }
}

/// Writes Power, Frenzy, Endurance, converted, and removable charge counts
/// (`CalcPerform.lua:928-965`).
fn main_counts(ch: &Charges<'_>, out: &mut CalcOutput, limits: [(f64, f64); 3]) {
    for ((kind, _, converted), (min, max)) in MAIN_CHARGES.iter().zip(limits) {
        let plural = format!("{kind}Charges");
        let mut count = if ch.flag(&format!("Condition:Use{plural}")) {
            ch.overridden(&plural).unwrap_or(max)
        } else {
            0.0
        };
        let converted_plural = format!("{converted}Charges");
        if ch.flag(&format!("{plural}ConvertTo{converted_plural}")) {
            let conv_max = out.number(&format!("{converted_plural}Max")).unwrap_or(0.0);
            let conv_min = out.number(&format!("{converted_plural}Min")).unwrap_or(0.0);
            out.set(&converted_plural, count.max(conv_max.min(conv_min)));
            count = 0.0;
        } else {
            count = count.max(max.min(min));
        }
        let mut removable = (count - min).max(0.0);
        if *kind == "Power" && removable > 0.0 {
            removable += ch.base("Multiplier:ExtraConsumablePowerCharges");
        }
        out.set(&plural, count);
        out.set(&format!("Removable{plural}"), removable);
    }
}

/// Writes secondary charge counts (`CalcPerform.lua:966-984`).
fn other_counts(ch: &Charges<'_>, out: &mut CalcOutput) {
    let max_of = |name: &str, out: &CalcOutput| out.number(&format!("{name}Max")).unwrap_or(0.0);
    for (kind, _) in FLAGGED_CHARGES {
        let name = format!("{kind}Charges");
        let count = if ch.flag(&format!("Use{name}")) {
            ch.overridden(&name).unwrap_or_else(|| max_of(&name, out))
        } else {
            0.0
        };
        out.set(&name, count);
    }
    let inspiration = if ch.env.is_minion {
        0.0
    } else {
        ch.overridden("InspirationCharges")
            .unwrap_or_else(|| max_of("InspirationCharges", out))
    };
    out.set("InspirationCharges", inspiration);
    let shrouds = if ch.flag("UseGhostShrouds") {
        ch.overridden("GhostShrouds").unwrap_or(3.0)
    } else {
        0.0
    };
    out.set("GhostShrouds", shrouds);
    for (name, default) in [("BloodCharges", None), ("SpiritCharges", Some(0.0))] {
        let cap = max_of(name, out);
        let value = ch.overridden(name).or(default).unwrap_or(cap).min(cap);
        out.set(name, value);
    }
    let crab_cap = max_of("CrabBarriers", out);
    out.set(
        "CrabBarriers",
        ch.overridden("CrabBarriers")
            .unwrap_or(crab_cap)
            .min(crab_cap),
    );
}

/// Applies `HaveMaximum<Kind>Charges` and computes totals (`CalcPerform.lua:985-995`).
fn finalize_totals(ch: &Charges<'_>, out: &mut CalcOutput, limits: [(f64, f64); 3]) {
    for ((kind, _, _), (_, max)) in MAIN_CHARGES.iter().zip(limits) {
        if ch.flag(&format!("HaveMaximum{kind}Charges")) {
            out.set(&format!("{kind}Charges"), max);
        }
    }
    let total: f64 = MAIN_CHARGES
        .iter()
        .map(|(k, _, _)| out.number(&format!("{k}Charges")).unwrap_or(0.0))
        .sum();
    let removable: f64 = MAIN_CHARGES
        .iter()
        .map(|(k, _, _)| out.number(&format!("Removable{k}Charges")).unwrap_or(0.0))
        .sum();
    out.set("TotalCharges", total);
    out.set("RemovableTotalCharges", removable);
}

/// Writes rage outputs when the player can gain rage.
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
        // `CalcPerform.lua:802-803`
        let cfg = EvalConfig::default();
        out.set(
            "InherentRageLossDelay",
            2.0 + env.db.sum(ModType::Base, &["InherentRageLossDelay"], &cfg),
        );
        let loss = if env.db.flag(&["InherentRageLossIsPrevented"], &cfg) {
            0.0
        } else {
            10.0 * (1.0 + env.db.sum(ModType::Inc, &["InherentRageLoss"], &cfg) / 100.0)
        };
        out.set("InherentRageLoss", loss);
    }
}

/// Publishes charge multipliers, stats, and conditions back into `env.db.state`.
fn publish(env: &mut Env, out: &CalcOutput) {
    for (multiplier, stat) in MULTIPLIERS {
        env.db
            .state
            .set_multiplier(multiplier, out.number(stat).unwrap_or(0.0));
    }
    for (kind, _, _) in MAIN_CHARGES {
        let count = out.number(&format!("{kind}Charges")).unwrap_or(0.0);
        env.db
            .state
            .set_condition(&format!("Have{kind}Charge"), count > 0.0);
    }
    for (name, value) in &out.numbers {
        if name.contains("Charge") || name.contains("GhostShroud") || name.contains("CrabBarrier") {
            env.db.state.set_stat(name, *value);
        }
    }
}

/// Computes charge limits, counts, and multipliers, writing outputs to `out` and `env.db.state`.
///
/// When `commit_overrides` is `true`, derived `FrenzyChargesMax`/`EnduranceChargesMax` overrides
/// from cross-charge limit flags are also written to `env.db`.
pub(in crate::calc) fn calculate(env: &mut Env, out: &mut CalcOutput, commit_overrides: bool) {
    let mut additions = Vec::new();
    {
        let ch = Charges {
            env,
            cfg: EvalConfig::default(),
        };
        let mut charge_limits = limits(&ch, out, &mut additions);
        other_limits(&ch, out, charge_limits);
        init_counts(out);
        minimum_is_maximum(&ch, out, &mut charge_limits);
        main_counts(&ch, out, charge_limits);
        other_counts(&ch, out);
        finalize_totals(&ch, out, charge_limits);
        rage(env, out);
    }
    if commit_overrides {
        for m in additions {
            env.db.add_mod(m.with_source("Charges"));
        }
    }
    publish(env, out);
}

/// Early charge pass during `setup` so buffs and skills see charge multipliers and conditions.
pub(super) fn calculate_early(env: &mut Env) {
    let mut scratch = CalcOutput::default();
    calculate(env, &mut scratch, false);
}
