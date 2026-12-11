//! Runic ward of the character.

use pob_core::mod_db::{Mod, ModStore, ModType};

use super::{cfg, round, scaled_converted_defence};
use crate::calc::conversion::{self, Resource};
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;

/// Part of the armour and evasion of the body armour that is also runic ward.
pub(super) fn body_armour_to_ward(env: &Env) -> f64 {
    let c = cfg();
    if !env.db.flag(&["ConvertBodyArmourArmourEvasionToWard"], &c) {
        return 0.0;
    }
    let names = ["BodyArmourArmourEvasionToWardPercent"];
    env.db.sum(ModType::Base, &names, &c) / 100.0
}

/// Adds a part of the armour and evasion of the body armour as runic ward. The character keeps the
/// armour and evasion (`CalcPerform.lua:1588-1599`), but the gear totals do not show that part.
pub(super) fn convert_body_armour_to_ward(env: &mut Env) {
    let share = body_armour_to_ward(env);
    let body = env.gear.slots.iter().find(|s| s.slot == "Body Armour");
    if let Some(slot) = body.filter(|_| share > 0.0) {
        let ward = (slot.armour + slot.evasion) * share;
        env.db.add_mod(Mod::number("Ward", ModType::Base, ward));
    }
}

/// Runic ward: converted/global/per-slot value with its increases (`Ward`, `Gear:Ward`).
pub(super) fn ward(env: &mut Env, out: &mut CalcOutput, converted: &[Resource]) {
    let c = cfg();
    let mut inc_names = vec!["Ward", "Defences"];
    if env.db.flag(&["EnergyShieldToWard"], &c) {
        inc_names.push("EnergyShield");
    }
    let more_names = ["Ward", "Defences"];
    let raw = conversion::find(converted, "Ward").map_or(0.0, |res| {
        scaled_converted_defence(env, res, &inc_names, &more_names, &c)
    });
    let double_body = env.db.flag(&["DoubleBodyArmourDefence"], &c);
    let gear_ward: f64 = env
        .gear
        .slots
        .iter()
        .map(|slot| {
            if slot.slot == "Body Armour" && double_body {
                slot.ward * 2.0
            } else {
                slot.ward
            }
        })
        .sum();
    let total = round(raw).max(0.0);
    out.set("Ward", total);
    env.db.state.set_stat("Ward", total);
    out.set("Gear:Ward", gear_ward);
}
