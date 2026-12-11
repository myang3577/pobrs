//! Charge counts, limits, and durations (`doActorCharges`, `CalcPerform.lua:995`).

use pob_core::mod_db::{Mod, ModStore, ModType};

use super::super::modlib::modifier;
use super::super::output::Poe1CalcOutput;
use super::super::setup::Env;
use super::{cfg, flag};

/// Config flags that become `Use<Name>` flag modifiers (`ConfigOptions.lua` `use*` checks).
const USE_OPTIONS: [(&str, &str); 8] = [
    ("usePowerCharges", "UsePowerCharges"),
    ("useFrenzyCharges", "UseFrenzyCharges"),
    ("useEnduranceCharges", "UseEnduranceCharges"),
    ("useBrineCharges", "UseBrineCharges"),
    ("useSiphoningCharges", "UseSiphoningCharges"),
    ("useChallengerCharges", "UseChallengerCharges"),
    ("useBlitzCharges", "UseBlitzCharges"),
    ("useGhostShrouds", "UseGhostShrouds"),
];

/// Config counts that become override modifiers. The flag is `true` for `countAllowZero` inputs;
/// a `count` input of zero is not applied.
const OVERRIDE_OPTIONS: [(&str, &str, bool); 13] = [
    ("overridePowerCharges", "PowerCharges", false),
    ("overrideFrenzyCharges", "FrenzyCharges", false),
    ("overrideEnduranceCharges", "EnduranceCharges", false),
    ("overrideBrineCharges", "BrineCharges", false),
    ("overrideSiphoningCharges", "SiphoningCharges", false),
    ("overrideChallengerCharges", "ChallengerCharges", false),
    ("overrideBlitzCharges", "BlitzCharges", false),
    ("overrideGhostShrouds", "GhostShrouds", false),
    ("overrideInspirationCharges", "InspirationCharges", true),
    ("overrideBloodCharges", "BloodCharges", true),
    ("overrideSpiritCharges", "SpiritCharges", true),
    ("overrideSpiritInfusion", "SpiritInfusion", true),
    ("overrideCrabBarriers", "CrabBarriers", true),
];

/// Adds the config charge flags and overrides. Call once: `calculate` runs more than once.
pub(super) fn add_config_mods(env: &mut Env<'_>) {
    let mut mods = Vec::new();
    for (option, name) in USE_OPTIONS {
        if env.config.flag(option) {
            mods.push(Mod::flag(name).with_source("Config"));
        }
    }
    for (option, name, allow_zero) in OVERRIDE_OPTIONS {
        if let Some(value) = env.config.input_number(option)
            && (allow_zero || value != 0.0)
        {
            mods.push(Mod::number(name, ModType::Override, value).with_source("Config"));
        }
    }
    for m in mods {
        env.db.add_mod(m);
    }
}

struct Charges<'a, 'e> {
    env: &'a Env<'e>,
    out: &'a mut Poe1CalcOutput,
}

impl Charges<'_, '_> {
    fn flag(&self, name: &str) -> bool {
        flag(self.env, name)
    }

    fn sum(&self, name: &str) -> f64 {
        self.env.db.sum(ModType::Base, &[name], &cfg())
    }

    fn sum_min0(&self, name: &str) -> f64 {
        self.sum(name).max(0.0)
    }

    fn over(&self, name: &str) -> Option<f64> {
        self.env
            .db
            .override_val(&[name], &cfg())
            .and_then(|v| v.as_number())
    }

    fn get(&self, name: &str) -> f64 {
        self.out.stat(name)
    }

    fn set(&mut self, name: &str, value: f64) {
        self.out.set(name, value);
    }

    fn duration(&mut self, charge: &str) {
        let name = format!("{charge}ChargesDuration");
        let value = (self.sum("ChargeDuration")
            * modifier(&self.env.db, &cfg(), &[name.as_str(), "ChargeDuration"]))
        .floor();
        self.set(&name, value);
    }

    /// Sets `<Charge>Min` from a flag chain: the other charge's minimum or maximum.
    fn derived(&mut self, charge: &str, from: &str) {
        let min_equals = self.flag(&format!("Minimum{from}ChargesEqualsMinimum{charge}Charges"));
        let min_is_max = self.flag(&format!("Minimum{from}ChargesIsMaximum{from}Charges"));
        let from_max = self.get(&format!("{from}ChargesMax"));
        let from_min = self.get(&format!("{from}ChargesMin"));
        let min = if min_equals {
            if min_is_max { from_max } else { from_min }
        } else {
            0.0
        };
        let max = if self.flag(&format!("Maximum{from}ChargesEqualsMaximum{charge}Charges")) {
            from_max
        } else {
            0.0
        };
        self.set(&format!("{charge}ChargesMin"), min.max(0.0));
        self.set(&format!("{charge}ChargesMax"), max.max(0.0));
    }
}

/// Maximum, minimum, and duration of the main charges and the derived charge types.
fn limits(c: &mut Charges<'_, '_>, db_additions: &mut Vec<Mod>) {
    let power_max = c
        .over("PowerChargesMax")
        .unwrap_or_else(|| c.sum_min0("PowerChargesMax"));
    c.set("PowerChargesMin", c.sum_min0("PowerChargesMin"));
    c.set("PowerChargesMax", power_max);
    c.duration("Power");
    let frenzy_is_power = c.flag("MaximumFrenzyChargesIsMaximumPowerCharges");
    if frenzy_is_power {
        db_additions.push(Mod::number(
            "FrenzyChargesMax",
            ModType::Override,
            power_max,
        ));
    }
    let frenzy_max = c.over("FrenzyChargesMax").unwrap_or_else(|| {
        if frenzy_is_power {
            power_max
        } else {
            c.sum_min0("FrenzyChargesMax")
        }
        .max(0.0)
    });
    c.set("FrenzyChargesMin", c.sum_min0("FrenzyChargesMin"));
    c.set("FrenzyChargesMax", frenzy_max);
    c.duration("Frenzy");
    let endurance_is_frenzy = c.flag("MaximumEnduranceChargesIsMaximumFrenzyCharges");
    if endurance_is_frenzy {
        db_additions.push(Mod::number(
            "EnduranceChargesMax",
            ModType::Override,
            frenzy_max,
        ));
    }
    let endurance_max = c.over("EnduranceChargesMax").unwrap_or_else(|| {
        if endurance_is_frenzy {
            frenzy_max
        } else {
            c.sum("EnduranceChargesMax")
        }
        .max(0.0)
    });
    c.set("EnduranceChargesMin", c.sum_min0("EnduranceChargesMin"));
    c.set("EnduranceChargesMax", endurance_max);
    c.duration("Endurance");
    for name in [
        "Siphoning",
        "Challenger",
        "Blitz",
        "Inspiration",
        "Blood",
        "Spirit",
    ] {
        let key = format!("{name}ChargesMax");
        c.set(&key, c.sum_min0(&key));
    }
    c.set("CrabBarriersMax", c.sum_min0("CrabBarriersMax"));
    c.set("BrineChargesMax", endurance_max.max(0.0));
    c.set(
        "SpiritInfusionsMax",
        c.sum("SpiritInfusionsMax")
            + if c.flag("Condition:CanGainSpiritInfusion") {
                10.0
            } else {
                0.0
            },
    );
}

/// Applies `Minimum<X>ChargesIsMaximum<X>Charges` (`CalcPerform.lua:1070`).
fn minimum_is_maximum(c: &mut Charges<'_, '_>) {
    for charge in ["Frenzy", "Endurance", "Power"] {
        if c.flag(&format!("Minimum{charge}ChargesIsMaximum{charge}Charges")) {
            let max = c.get(&format!("{charge}ChargesMax"));
            c.set(&format!("{charge}ChargesMin"), max);
        }
    }
}

/// Current count of a charge that follows `Use<Charge>` and the config override.
fn used(c: &Charges<'_, '_>, plural: &str, fallback: f64) -> f64 {
    if c.flag(&format!("Use{plural}")) {
        c.over(plural).unwrap_or(fallback)
    } else {
        0.0
    }
}

/// Counts of the power, frenzy, and endurance charges and the charge types they convert to.
fn main_counts(c: &mut Charges<'_, '_>) {
    for (charge, converted) in [
        ("Power", "Absorption"),
        ("Frenzy", "Affliction"),
        ("Endurance", "Brutal"),
    ] {
        let plural = format!("{charge}Charges");
        let max = c.get(&format!("{plural}Max"));
        let min = c.get(&format!("{plural}Min"));
        let count = used(c, &plural, max);
        let converted_plural = format!("{converted}Charges");
        let value = if c.flag(&format!("{plural}ConvertTo{converted_plural}")) {
            let converted_max = c.get(&format!("{converted_plural}Max"));
            let converted_min = c.get(&format!("{converted_plural}Min"));
            c.set(
                &converted_plural,
                count.max(converted_max.min(converted_min)),
            );
            0.0
        } else {
            count.max(max.min(min))
        };
        c.set(&plural, value);
        c.set(&format!("Removable{plural}"), (value - min).max(0.0));
    }
}

/// Counts of the remaining charge types.
fn other_counts(c: &mut Charges<'_, '_>) {
    if c.flag("UseBrineCharges")
        && c.flag("CanGainBrineCharges")
        && !c.flag("EnduranceChargesConvertToBrutalCharges")
    {
        let max = c.get("BrineChargesMax");
        c.set("BrineCharges", c.over("BrineCharges").unwrap_or(max));
    }
    for name in ["Siphoning", "Challenger", "Blitz"] {
        let plural = format!("{name}Charges");
        let max = c.get(&format!("{plural}Max"));
        c.set(&plural, used(c, &plural, max));
    }
    let inspiration_max = c.get("InspirationChargesMax");
    if !c.env.is_minion {
        c.set(
            "InspirationCharges",
            c.over("InspirationCharges").unwrap_or(inspiration_max),
        );
    }
    if c.flag("UseGhostShrouds") {
        c.set("GhostShrouds", c.over("GhostShrouds").unwrap_or(3.0));
    }
    let blood_max = c.get("BloodChargesMax");
    c.set(
        "BloodCharges",
        c.over("BloodCharges").unwrap_or(blood_max).min(blood_max),
    );
    let spirit_max = c.get("SpiritChargesMax");
    c.set(
        "SpiritCharges",
        c.over("SpiritCharges").unwrap_or(0.0).min(spirit_max),
    );
    let infusion_max = c.get("SpiritInfusionsMax");
    c.set(
        "SpiritInfusions",
        c.over("SpiritInfusion").unwrap_or(0.0).min(infusion_max),
    );
    let crab_max = c.get("CrabBarriersMax");
    c.set(
        "CrabBarriers",
        c.over("CrabBarriers").unwrap_or(crab_max).min(crab_max),
    );
}

const MULTIPLIERS: [(&str, &str); 19] = [
    ("PowerCharge", "PowerCharges"),
    ("RemovablePowerCharge", "RemovablePowerCharges"),
    ("FrenzyCharge", "FrenzyCharges"),
    ("RemovableFrenzyCharge", "RemovableFrenzyCharges"),
    ("EnduranceCharge", "EnduranceCharges"),
    ("RemovableEnduranceCharge", "RemovableEnduranceCharges"),
    ("TotalCharges", "TotalCharges"),
    ("RemovableTotalCharges", "RemovableTotalCharges"),
    ("SiphoningCharge", "SiphoningCharges"),
    ("ChallengerCharge", "ChallengerCharges"),
    ("BlitzCharge", "BlitzCharges"),
    ("InspirationCharge", "InspirationCharges"),
    ("GhostShroud", "GhostShrouds"),
    ("CrabBarrier", "CrabBarriers"),
    ("BrutalCharge", "BrutalCharges"),
    ("BrineCharge", "BrineCharges"),
    ("AbsorptionCharge", "AbsorptionCharges"),
    ("AfflictionCharge", "AfflictionCharges"),
    ("BloodCharge", "BloodCharges"),
];

/// Sets the charge outputs, multipliers, and stats.
pub(super) fn calculate(env: &mut Env<'_>, out: &mut Poe1CalcOutput, commit_overrides: bool) {
    let mut additions = Vec::new();
    {
        let mut c = Charges { env, out };
        limits(&mut c, &mut additions);
        for (charge, from) in [
            ("Brutal", "Endurance"),
            ("Absorption", "Power"),
            ("Affliction", "Frenzy"),
        ] {
            c.derived(charge, from);
        }
        for name in [
            "Siphoning",
            "Challenger",
            "Blitz",
            "Inspiration",
            "Brutal",
            "Absorption",
            "Affliction",
            "Blood",
            "Spirit",
        ] {
            c.set(&format!("{name}Charges"), 0.0);
        }
        for name in ["GhostShrouds", "BrineCharges", "SpiritInfusions"] {
            c.set(name, 0.0);
        }
        minimum_is_maximum(&mut c);
        main_counts(&mut c);
        other_counts(&mut c);
        for charge in ["Power", "Frenzy", "Endurance"] {
            if c.flag(&format!("HaveMaximum{charge}Charges")) {
                let max = c.get(&format!("{charge}ChargesMax"));
                c.set(&format!("{charge}Charges"), max);
            }
        }
        let total: f64 = ["Power", "Frenzy", "Endurance"]
            .iter()
            .map(|n| c.get(&format!("{n}Charges")))
            .sum();
        let removable: f64 = ["Power", "Frenzy", "Endurance"]
            .iter()
            .map(|n| c.get(&format!("Removable{n}Charges")))
            .sum();
        c.set("TotalCharges", total);
        c.set("RemovableTotalCharges", removable);
    }
    if commit_overrides {
        for m in additions {
            env.db.add_mod(m.with_source("Charges"));
        }
    }
    publish(env, out);
}

fn publish(env: &mut Env<'_>, out: &Poe1CalcOutput) {
    for (multiplier, stat) in MULTIPLIERS {
        env.db.state.set_multiplier(multiplier, out.stat(stat));
    }
    env.db
        .state
        .set_multiplier("PowerChargeMax", out.stat("PowerChargesMax"));
    env.db
        .state
        .set_multiplier("SpiritCharge", out.stat("SpiritCharges"));
    env.db
        .state
        .set_multiplier("SpiritInfusion", out.stat("SpiritInfusions"));
    for name in out.stats.keys().filter(|k| k.contains("Charges")) {
        env.db.state.set_stat(name, out.stat(name));
    }
}
