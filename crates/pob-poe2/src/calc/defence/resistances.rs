//! Resistances and their maximums (`CalcDefence.lua:860-1015`).

use pob_core::mod_db::{Mod, ModStore, ModType, ModValue};

use super::{calcs, cfg, modifier};
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;

/// Lowest resistance (`data.misc.ResistFloor`).
const RESIST_FLOOR: f64 = -200.0;
/// Highest value of a maximum resistance (`data.misc.MaxResistCap`).
const MAX_RESIST_CAP: f64 = 90.0;
/// Resistance types in upstream order, with a flag for the elemental ones.
const RESISTS: &[(&str, bool)] = &[
    ("Fire", true),
    ("Cold", true),
    ("Lightning", true),
    ("Chaos", false),
];

/// Flags that make a defence increased by a resistance.
const RESISTANCE_BONUSES: [(&str, &str, &str); 9] = [
    (
        "EnergyShieldIncreasedByOvercappedColdRes",
        "EnergyShield",
        "ColdResistOverCap",
    ),
    (
        "EnergyShieldIncreasedByUncappedColdRes",
        "EnergyShield",
        "ColdResistTotal",
    ),
    (
        "ArmourIncreasedByUncappedFireRes",
        "Armour",
        "FireResistTotal",
    ),
    (
        "ArmourIncreasedByOvercappedFireRes",
        "Armour",
        "FireResistOverCap",
    ),
    (
        "EvasionRatingIncreasedByUncappedColdRes",
        "Evasion",
        "ColdResistTotal",
    ),
    (
        "EvasionRatingIncreasedByUncappedLightningRes",
        "Evasion",
        "LightningResistTotal",
    ),
    (
        "EvasionRatingIncreasedByOvercappedColdRes",
        "Evasion",
        "ColdResistOverCap",
    ),
    (
        "EvasionRatingIncreasedByOvercappedLightningRes",
        "Evasion",
        "LightningResistOverCap",
    ),
    (
        "AilmentThresholdIncreasedByUncappedChaosRes",
        "AilmentThreshold",
        "ChaosResistTotal",
    ),
];

/// Adds the increases of the defences that depend on a resistance (`CalcDefence.lua:1144-1199`).
fn add_resistance_bonuses(env: &mut Env, out: &CalcOutput) {
    for (flag, stat, resistance) in RESISTANCE_BONUSES {
        if env.db.flag(&[flag], &cfg()) {
            let value = out.number(resistance).unwrap_or(0.0);
            env.db.add_mod(Mod::number(stat, ModType::Inc, value));
        }
    }
}

/// Adds the part of the modifiers of a resistance that another resistance gets
/// (`CalcDefence.lua:864-907`).
fn convert_resistances(env: &mut Env) {
    for (rule, stat) in [("MaxRes", "ResistMax"), ("Res", "Resist")] {
        for (from, _) in RESISTS {
            for (to, _) in RESISTS {
                let rate_name = format!("{from}{rule}ConvertTo{to}");
                let rate = env.db.sum(ModType::Base, &[&rate_name], &cfg()) / 100.0;
                if rate != 0.0 {
                    convert_resistance(env, &format!("{from}{stat}"), &format!("{to}{stat}"), rate);
                }
            }
        }
    }
}

/// Adds `rate` of the modifiers of the stat `from` to the stat `to`, without the base value of a
/// character.
fn convert_resistance(env: &mut Env, from: &str, to: &str, rate: f64) {
    let entries = env.db.tabulate(None, &[from], &cfg());
    for entry in entries {
        let modifier = entry.source_mod;
        let converts = match modifier.mod_type {
            ModType::Base => modifier.source.as_deref() != Some("Base"),
            ModType::Inc | ModType::More => from.ends_with("Resist"),
            _ => false,
        };
        if let (true, Some(value)) = (converts, entry.value.as_number()) {
            let source = modifier.source.unwrap_or_default();
            env.db
                .add_mod(Mod::number(to, modifier.mod_type, value * rate).with_source(&source));
        }
    }
}

/// Resistances and their maximums.
pub(super) fn resistances(
    env: &mut Env,
    out: &mut CalcOutput,
    mut breakdown: Option<&mut pob_core::breakdown::StatBreakdown>,
) {
    let c = cfg();
    convert_resistances(env);
    out.set("PhysicalResist", 0.0);
    for (elem, elemental) in RESISTS {
        let names: Vec<String> = if *elemental {
            vec![format!("{elem}Resist"), "ElementalResist".to_owned()]
        } else {
            vec![format!("{elem}Resist")]
        };
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let max_key = format!("{elem}ResistMax");
        let max_names: Vec<&str> = if *elemental {
            vec![&max_key, "ElementalResistMax"]
        } else {
            vec![&max_key]
        };
        if let Some(b) = breakdown.as_deref_mut().filter(|b| b.stat_key == names[0]) {
            b.add_scaled(&env.db, &names, &c);
            b.add_query(&env.db, ModType::Override, &names, &c);
            b.add_entries(&env.db, ModType::Base, &max_names, &c);
            b.add_entries(&env.db, ModType::Override, &[&max_key], &c);
        }
        let total = match env.db.override_val(&names, &c) {
            Some(ModValue::Number(n)) => n,
            _ => env.db.sum(ModType::Base, &names, &c) * modifier(env, &names).max(0.0),
        }
        .trunc();
        let max = match env.db.override_val(&[&max_key], &c) {
            Some(ModValue::Number(n)) => n,
            _ => env
                .db
                .sum(ModType::Base, &max_names, &c)
                .min(MAX_RESIST_CAP),
        }
        .trunc();
        let final_value = total.min(max).max(RESIST_FLOOR);
        if let Some(b) = out.breakdown() {
            calcs::pools::resist(b, &format!("{elem}Resist"), (RESIST_FLOOR, max, total));
        }
        out.set(&format!("{elem}ResistTotal"), total);
        out.set(&format!("{elem}Resist"), final_value);
        out.set(&format!("{elem}ResistOverCap"), (total - max).max(0.0));
        out.set(
            &format!("{elem}ResistOver75"),
            (final_value - 75.0).max(0.0),
        );
        out.set(
            &format!("Missing{elem}Resist"),
            (max - final_value).max(0.0),
        );
        out.set(&format!("{elem}ResistOverTime"), final_value);
        out.set(&format!("{elem}ResistMax"), max);
        totem_resistances(env, out, elem, *elemental);
    }
    add_resistance_bonuses(env, out);
}

fn totem_resistances(env: &Env, out: &mut CalcOutput, elem: &str, elemental: bool) {
    let c = cfg();
    let t_key = format!("Totem{elem}Resist");
    let t_max_key = format!("Totem{elem}ResistMax");
    let t_names: Vec<&str> = if elemental {
        vec![&t_key, "TotemElementalResist"]
    } else {
        vec![&t_key]
    };
    let t_max_names: Vec<&str> = if elemental {
        vec![&t_max_key, "TotemElementalResistMax"]
    } else {
        vec![&t_max_key]
    };
    let totem_total = match env.db.override_val(&[&t_key], &c) {
        Some(ModValue::Number(n)) => n,
        _ => env.db.sum(ModType::Base, &t_names, &c) * modifier(env, &t_names).max(0.0),
    }
    .trunc();
    let totem_max = match env.db.override_val(&[&t_max_key], &c) {
        Some(ModValue::Number(n)) => n,
        _ => env
            .db
            .sum(ModType::Base, &t_max_names, &c)
            .min(MAX_RESIST_CAP),
    }
    .trunc();
    let totem_final = totem_total.min(totem_max).max(RESIST_FLOOR);
    if let Some(b) = out.breakdown() {
        calcs::pools::resist(b, &t_key, (RESIST_FLOOR, totem_max, totem_total));
    }
    out.set(&t_key, totem_final);
    out.set(&format!("{t_key}Total"), totem_total);
    out.set(
        &format!("{t_key}OverCap"),
        (totem_total - totem_max).max(0.0),
    );
    out.set(
        &format!("Missing{t_key}"),
        (totem_max - totem_final).max(0.0),
    );
}
