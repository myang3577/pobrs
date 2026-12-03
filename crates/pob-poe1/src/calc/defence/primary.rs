//! Energy shield, armour, evasion, and ward (`CalcDefence` primary defences).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::super::gear::ItemDefences;
use super::super::modlib::{modifier, round};
use super::super::output::Poe1CalcOutput;
use super::super::setup::Env;
use super::{cfg, flag};

const ARMOUR_SLOTS: [&str; 5] = ["Helmet", "Gloves", "Boots", "Body Armour", "Weapon 2"];

/// Totals of the four primary defences before rounding.
#[derive(Default)]
struct Totals {
    energy_shield: f64,
    armour: f64,
    evasion: f64,
    ward: f64,
}

fn slot_cfg(slot: &str) -> EvalConfig {
    EvalConfig {
        slot_name: Some(slot.to_owned()),
        ..EvalConfig::default()
    }
}

fn gear_defences(env: &Env<'_>, iron_reflexes: bool, totals: &mut Totals) {
    for slot in ARMOUR_SLOTS {
        let Some(d) = env.item(slot).and_then(|item| item.defences) else {
            continue;
        };
        let cfg = slot_cfg(slot);
        let esa = format!("{slot}ESAndArmour");
        let m = |names: &[&str]| modifier(&env.db, &cfg, names);
        totals.ward += d.ward * m(&["Ward", "Defences"]);
        totals.energy_shield += d.energy_shield * m(&["EnergyShield", "Defences", &esa]);
        totals.armour += d.armour * m(&["Armour", "ArmourAndEvasion", "Defences", &esa]);
        add_evasion(env, &d, &cfg, iron_reflexes, totals);
    }
}

fn add_evasion(
    env: &Env<'_>,
    d: &ItemDefences,
    cfg: &EvalConfig,
    iron_reflexes: bool,
    totals: &mut Totals,
) {
    let names = ["Evasion", "ArmourAndEvasion", "Defences"];
    if iron_reflexes {
        let armour_names = ["Armour", "Evasion", "ArmourAndEvasion", "Defences"];
        totals.armour += d.evasion * modifier(&env.db, cfg, &armour_names);
    } else {
        totals.evasion += d.evasion * modifier(&env.db, cfg, &names);
    }
}

fn global_defences(env: &Env<'_>, iron_reflexes: bool, totals: &mut Totals) {
    let cfg = cfg();
    let base = |names: &[&str]| env.db.sum(ModType::Base, names, &cfg);
    let m = |names: &[&str]| modifier(&env.db, &cfg, names);
    totals.ward += base(&["Ward"]).max(0.0) * m(&["Ward", "Defences"]);
    totals.energy_shield += base(&["EnergyShield"]).max(0.0) * m(&["EnergyShield", "Defences"]);
    totals.armour += base(&["Armour", "ArmourAndEvasion"]).max(0.0)
        * m(&["Armour", "ArmourAndEvasion", "Defences"]);
    let evasion = base(&["Evasion", "ArmourAndEvasion"]).max(0.0);
    if iron_reflexes {
        totals.armour += evasion * m(&["Armour", "Evasion", "ArmourAndEvasion", "Defences"]);
    } else {
        totals.evasion += evasion * m(&["Evasion", "ArmourAndEvasion", "Defences"]);
    }
}

/// Sets `EnergyShield`, `Armour`, `Evasion`, and `Ward`.
pub(super) fn calculate(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    let iron_reflexes = flag(env, "IronReflexes");
    let mut totals = Totals::default();
    gear_defences(env, iron_reflexes, &mut totals);
    global_defences(env, iron_reflexes, &mut totals);
    out.set("EnergyShield", round(totals.energy_shield).max(0.0));
    out.set("Armour", round(totals.armour).max(0.0));
    out.set("Evasion", round(totals.evasion).max(0.0));
    out.set("Ward", totals.ward.floor().max(0.0));
    env.db
        .state
        .set_stat("EnergyShield", out.stat("EnergyShield"));
    env.db.state.set_stat("Armour", out.stat("Armour"));
    env.db.state.set_stat("Evasion", out.stat("Evasion"));
}
