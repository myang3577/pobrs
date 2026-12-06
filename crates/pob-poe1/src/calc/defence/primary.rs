//! Energy shield, armour, evasion, and ward (`CalcDefence` primary defences).

use pob_core::breakdown::StatBreakdown;
use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType};

use super::super::gear::ItemDefences;
use super::super::modlib::{modifier, round};
use super::super::output::Poe1CalcOutput;
use super::super::setup::Env;
use super::{cfg, flag};
use crate::calc::breakdown::{DefenceStage, item_source};

const ARMOUR_SLOTS: [&str; 6] = [
    "Helmet",
    "Gloves",
    "Boots",
    "Body Armour",
    "Weapon 2",
    "Weapon 3",
];

/// Totals of the four primary defences before rounding.
#[derive(Default)]
struct Totals {
    energy_shield: f64,
    armour: f64,
    evasion: f64,
    ward: f64,
    /// Evasion from gear before modifiers (`gearEvasion`).
    gear_evasion: f64,
    /// Armour, energy shield, and ward from gear before modifiers (`Gear:` outputs).
    gear_armour: f64,
    gear_energy_shield: f64,
    gear_ward: f64,
}

/// Global switches that change how defences combine.
#[derive(Clone, Copy)]
struct Rules {
    iron_reflexes: bool,
    es_to_ward: bool,
    armour_es_to_life: bool,
}

impl Rules {
    fn read(env: &Env<'_>) -> Self {
        Self {
            iron_reflexes: flag(env, "IronReflexes"),
            es_to_ward: flag(env, "EnergyShieldToWard"),
            armour_es_to_life: flag(env, "ConvertArmourESToLife"),
        }
    }
}

fn slot_cfg(slot: &str) -> EvalConfig {
    EvalConfig {
        slot_name: Some(slot.to_owned()),
        ..EvalConfig::default()
    }
}

/// Defence values of a slot after the `GainNo<Defence>From<Slot>` flags and the body armour
/// conversion to ward.
fn slot_bases(env: &Env<'_>, slot: &str, d: &ItemDefences, rules: Rules) -> ItemDefences {
    let gain = |kind: &str, value: f64| {
        if flag(env, &format!("GainNo{kind}From{slot}")) {
            0.0
        } else {
            value
        }
    };
    let no_armour = flag(env, &format!("GainNoArmourFrom{slot}"));
    let evasion = if rules.iron_reflexes && no_armour {
        0.0
    } else {
        gain("Evasion", d.evasion)
    };
    let mut bases = ItemDefences {
        armour: gain("Armour", d.armour),
        evasion,
        energy_shield: gain("EnergyShield", d.energy_shield),
        ward: gain("Ward", d.ward),
        block: d.block,
    };
    if slot == "Body Armour" && flag(env, "ConvertBodyArmourArmourEvasionToWard") {
        let share = (env.db.sum(
            ModType::Base,
            &["BodyArmourArmourEvasionToWardPercent"],
            &cfg(),
        ) / 100.0)
            .min(1.0);
        let (armour, evasion) = (bases.armour * share, bases.evasion * share);
        bases.armour -= armour;
        bases.evasion -= evasion;
        bases.ward += armour + evasion;
    }
    bases
}

fn gear_defences(env: &Env<'_>, rules: Rules, totals: &mut Totals) {
    for slot in ARMOUR_SLOTS {
        let Some(d) = env.item(slot).and_then(|item| item.defences) else {
            continue;
        };
        let d = slot_bases(env, slot, &d, rules);
        let cfg = slot_cfg(slot);
        let esa = format!("{slot}ESAndArmour");
        let m = |names: &[&str]| modifier(&env.db, &cfg, names);
        if d.ward > 0.0 {
            totals.gear_ward += d.ward;
            totals.ward += d.ward * ward_modifier(env, &cfg, rules);
        }
        if d.energy_shield > 0.0 {
            if rules.es_to_ward {
                totals.gear_energy_shield += d.energy_shield;
                totals.energy_shield +=
                    d.energy_shield * env.db.more(&["EnergyShield", "Defences"], &cfg);
            } else if !rules.armour_es_to_life {
                totals.gear_energy_shield += d.energy_shield;
                totals.energy_shield += d.energy_shield * m(&["EnergyShield", "Defences", &esa]);
            }
        }
        if d.armour > 0.0 {
            totals.gear_armour += d.armour;
            totals.armour += d.armour * m(&["Armour", "ArmourAndEvasion", "Defences", &esa]);
        }
        if d.evasion > 0.0 {
            totals.gear_evasion += d.evasion;
            add_evasion(env, d.evasion, &cfg, rules.iron_reflexes, totals);
        }
    }
}

/// Ward modifier. `EnergyShieldToWard` makes increased energy shield apply to ward.
fn ward_modifier(env: &Env<'_>, cfg: &EvalConfig, rules: Rules) -> f64 {
    if rules.es_to_ward {
        let inc = env
            .db
            .sum(ModType::Inc, &["Ward", "Defences", "EnergyShield"], cfg);
        (1.0 + inc / 100.0) * env.db.more(&["Ward", "Defences"], cfg)
    } else {
        modifier(&env.db, cfg, &["Ward", "Defences"])
    }
}

fn add_evasion(
    env: &Env<'_>,
    base: f64,
    cfg: &EvalConfig,
    iron_reflexes: bool,
    totals: &mut Totals,
) {
    if iron_reflexes {
        let names = ["Armour", "Evasion", "ArmourAndEvasion", "Defences"];
        totals.armour += base * modifier(&env.db, cfg, &names);
    } else {
        let names = ["Evasion", "ArmourAndEvasion", "Defences"];
        totals.evasion += base * modifier(&env.db, cfg, &names);
    }
}

fn global_defences(env: &Env<'_>, rules: Rules, totals: &mut Totals) {
    let cfg = cfg();
    let base = |names: &[&str]| env.db.sum(ModType::Base, names, &cfg);
    let m = |names: &[&str]| modifier(&env.db, &cfg, names);
    let ward = base(&["Ward"]);
    if ward > 0.0 {
        totals.ward += ward * ward_modifier(env, &cfg, rules);
    }
    let es = base(&["EnergyShield"]);
    if es > 0.0 {
        totals.energy_shield += es
            * if rules.es_to_ward {
                env.db.more(&["EnergyShield", "Defences"], &cfg)
            } else {
                m(&["EnergyShield", "Defences"])
            };
    }
    let armour = base(&["Armour", "ArmourAndEvasion"]);
    if armour > 0.0 {
        totals.armour += armour * m(&["Armour", "ArmourAndEvasion", "Defences"]);
    }
    let evasion = base(&["Evasion", "ArmourAndEvasion"]);
    if evasion > 0.0 {
        add_evasion(env, evasion, &cfg, rules.iron_reflexes, totals);
    }
}

/// Armour, energy shield, and evasion converted from life, mana, and evasion.
fn conversions(env: &Env<'_>, totals: &mut Totals) {
    let cfg = cfg();
    let base = |names: &[&str]| env.db.sum(ModType::Base, names, &cfg);
    let m = |names: &[&str]| modifier(&env.db, &cfg, names);
    let chaos_inoculation = flag(env, "ChaosInoculation");
    let mana_to_armour = base(&["ManaConvertToArmour"]);
    if mana_to_armour > 0.0 {
        let armour = 2.0 * base(&["Mana"]) * mana_to_armour / 100.0;
        totals.armour += armour * m(&["Mana", "Armour", "ArmourAndEvasion", "Defences"]);
    }
    let mana_to_es = base(&["ManaGainAsEnergyShield"]);
    if mana_to_es > 0.0 {
        let es = base(&["Mana"]) * mana_to_es / 100.0;
        totals.energy_shield += es * m(&["Mana", "EnergyShield", "Defences"]);
    }
    let life_to_armour = base(&["LifeGainAsArmour"]);
    if life_to_armour > 0.0 {
        totals.armour += if chaos_inoculation {
            1.0
        } else {
            base(&["Life"]) * life_to_armour / 100.0
                * m(&["Life", "Armour", "ArmourAndEvasion", "Defences"])
        };
    }
    let life_to_es = base(&["LifeConvertToEnergyShield", "LifeGainAsEnergyShield"]);
    if life_to_es > 0.0 {
        totals.energy_shield += if chaos_inoculation {
            1.0
        } else {
            base(&["Life"]) * life_to_es / 100.0 * m(&["Life", "EnergyShield", "Defences"])
        };
    }
    let evasion_to_armour = base(&["EvasionGainAsArmour"]);
    if evasion_to_armour > 0.0 {
        let evasion = base(&["Evasion", "ArmourAndEvasion"]) + totals.gear_evasion;
        totals.armour += evasion * evasion_to_armour / 100.0
            * m(&["Evasion", "Armour", "ArmourAndEvasion", "Defences"]);
    }
}

fn overridden(env: &Env<'_>, name: &str) -> Option<f64> {
    env.db
        .override_val(&[name], &cfg())
        .and_then(|v| v.as_number())
}

/// Adds the energy shield of equipped armour as life (`CalcPerform.lua:1564`).
pub(super) fn armour_es_to_life(env: &mut Env<'_>) {
    if !flag(env, "ConvertArmourESToLife") {
        return;
    }
    let mods: Vec<_> = ARMOUR_SLOTS
        .iter()
        .filter_map(|slot| {
            let base = env.item(slot)?.defences?.energy_shield;
            (base > 0.0).then(|| {
                Mod::number("Life", ModType::Base, base).with_source(&format!("{slot} ES to Life"))
            })
        })
        .collect();
    for m in mods {
        env.db.add_mod(m);
    }
}

/// Sets `<Defence>On<Slot>` for the base defences of the armour slots (`CalcDefence.lua:484`).
fn slot_outputs(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    for slot in ARMOUR_SLOTS {
        let Some(d) = env.item(slot).and_then(|item| item.defences) else {
            continue;
        };
        for (name, base) in [
            ("Ward", d.ward),
            ("EnergyShield", d.energy_shield),
            ("Armour", d.armour),
            ("Evasion", d.evasion),
        ] {
            if base > 0.0 && !flag(env, &format!("GainNo{name}From{slot}")) {
                let key = format!("{name}On{slot}");
                out.set(&key, base);
                env.db.state.set_stat(&key, base);
            }
        }
    }
    for (flag_name, target, res_key) in [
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
            "EvasionRatingIncreasedByOvercappedColdRes",
            "Evasion",
            "ColdResistOverCap",
        ),
    ] {
        if flag(env, flag_name) {
            env.db
                .add_mod(Mod::number(target, ModType::Inc, out.stat(res_key)));
        }
    }
}

/// Sets `EnergyShield`, `Armour`, `Evasion`, and `Ward`.
pub(super) fn calculate(
    env: &mut Env<'_>,
    out: &mut Poe1CalcOutput,
    capture: &mut impl FnMut(DefenceStage<'_>, &Env<'_>),
) {
    let rules = Rules::read(env);
    slot_outputs(env, out);
    capture(DefenceStage::Primary, env);
    let mut totals = Totals::default();
    gear_defences(env, rules, &mut totals);
    global_defences(env, rules, &mut totals);
    conversions(env, &mut totals);
    let es =
        overridden(env, "EnergyShield").unwrap_or_else(|| round(totals.energy_shield).max(0.0));
    let armour = overridden(env, "Armour").unwrap_or_else(|| round(totals.armour).max(0.0));
    let evasion = round(totals.evasion).max(0.0);
    let mut es_cap = es;
    if flag(env, "ArmourESRecoveryCap") {
        es_cap = es_cap.min(armour);
    }
    if flag(env, "EvasionESRecoveryCap") {
        es_cap = es_cap.min(evasion);
    }
    if env.config.flag("conditionLowEnergyShield") {
        let low = env
            .constants
            .and_then(|c| c.misc_const("LowPoolThreshold"))
            .unwrap_or(0.5);
        es_cap = es_cap.min(es * low);
    }
    out.set("EnergyShield", es);
    out.set("EnergyShieldRecoveryCap", es_cap);
    out.set("Armour", armour);
    out.set("Evasion", evasion);
    for (name, mod_name) in [
        ("MeleeEvasion", "MeleeEvasion"),
        ("ProjectileEvasion", "ProjectileEvasion"),
    ] {
        let scaled = totals.evasion * modifier(&env.db, &cfg(), &[mod_name]);
        out.set(name, round(scaled).max(0.0));
    }
    out.set("Gear:Ward", totals.gear_ward);
    out.set("Gear:EnergyShield", totals.gear_energy_shield);
    out.set("Gear:Armour", totals.gear_armour);
    out.set("Gear:Evasion", totals.gear_evasion);
    out.set("Ward", totals.ward.floor().max(0.0));
    env.db.state.set_stat("EnergyShield", es);
    env.db.state.set_stat("Armour", armour);
    env.db.state.set_stat("Evasion", evasion);
}

pub(in crate::calc) fn primary_breakdown(b: &mut StatBreakdown, env: &Env<'_>, key: &str) {
    let rules = Rules::read(env);
    let cfg = cfg();
    let db = &env.db;
    let base: &[&str] = match key {
        "Armour" if rules.iron_reflexes => &["Armour", "Evasion", "ArmourAndEvasion"],
        "Armour" | "Evasion" => &[key, "ArmourAndEvasion"],
        _ => &[key],
    };
    let mut more = base.to_vec();
    more.push("Defences");
    let mut inc = more.clone();
    if key == "Ward" && rules.es_to_ward {
        inc.push("EnergyShield");
    }
    b.add_query(db, ModType::Base, base, &cfg);
    if key != "EnergyShield" || !rules.es_to_ward {
        b.add_query(db, ModType::Inc, &inc, &cfg);
    }
    b.add_query(db, ModType::More, &more, &cfg);
    if matches!(key, "Armour" | "EnergyShield") {
        b.add_query(db, ModType::Override, &[key], &cfg);
    }
    capture_gear(b, env, key, rules, &inc, &more);
    let conversion: &[&str] = match key {
        "Armour" => &[
            "ManaConvertToArmour",
            "LifeGainAsArmour",
            "EvasionGainAsArmour",
        ],
        "EnergyShield" => &[
            "ManaGainAsEnergyShield",
            "LifeConvertToEnergyShield",
            "LifeGainAsEnergyShield",
        ],
        "Ward" => &["BodyArmourArmourEvasionToWardPercent"],
        _ => &[],
    };
    b.add_entries(db, ModType::Base, conversion, &cfg);
}

fn capture_gear(
    b: &mut StatBreakdown,
    env: &Env<'_>,
    key: &str,
    rules: Rules,
    inc: &[&str],
    more: &[&str],
) {
    for slot in ARMOUR_SLOTS {
        let Some(d) = env.item(slot).and_then(|item| item.defences) else {
            continue;
        };
        let d = slot_bases(env, slot, &d, rules);
        let value = gear_base(d, key, rules);
        if value != 0.0 {
            b.add_base(key, value, &item_source(env, slot));
            capture_slot_scale(b, env, slot, key, inc, more);
        }
    }
}

fn gear_base(d: ItemDefences, key: &str, rules: Rules) -> f64 {
    match key {
        "Armour" if rules.iron_reflexes => d.armour + d.evasion,
        "Armour" => d.armour,
        "Evasion" if !rules.iron_reflexes => d.evasion,
        "EnergyShield" if rules.es_to_ward || !rules.armour_es_to_life => d.energy_shield,
        "Ward" => d.ward,
        _ => 0.0,
    }
}

fn capture_slot_scale(
    b: &mut StatBreakdown,
    env: &Env<'_>,
    slot: &str,
    key: &str,
    inc: &[&str],
    more: &[&str],
) {
    let cfg = slot_cfg(slot);
    let slot_mod = format!("{slot}ESAndArmour");
    for (kind, names) in [(ModType::Inc, inc), (ModType::More, more)] {
        let mut names = names.to_vec();
        if matches!(key, "Armour" | "EnergyShield") {
            names.push(&slot_mod);
        }
        b.add_entries(&env.db, kind, &names, &cfg);
    }
}
