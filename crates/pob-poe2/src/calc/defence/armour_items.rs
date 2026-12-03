//! Defences of single armour items and of all armour items (`CalcDefence.lua:805-856`).

use pob_core::mod_db::ModStore;

use super::cfg;
use crate::calc::items::SlotDefence;
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;

/// Mods that scale the defences of the body armour.
struct BodyArmourMods {
    double_body: bool,
    unbreakable: bool,
    iron_reflexes: bool,
}

/// Raw and final value of each defence of a slot, in the order of [`KINDS`].
fn slot_defences(slot: &SlotDefence, mods: &BodyArmourMods) -> [(f64, f64); 4] {
    let is_body = slot.slot == "Body Armour";
    let body_mult = if is_body && mods.double_body {
        2.0
    } else {
        1.0
    };
    let armour_mult = if is_body && mods.unbreakable {
        2.0
    } else {
        1.0
    };
    let evasion_mult = if is_body && mods.unbreakable && mods.iron_reflexes {
        2.0
    } else {
        1.0
    };
    [
        (slot.armour, slot.armour * body_mult * armour_mult),
        (slot.evasion, slot.evasion * body_mult * evasion_mult),
        (slot.energy_shield, slot.energy_shield * body_mult),
        (slot.ward, slot.ward * body_mult),
    ]
}

const KINDS: [&str; 4] = ["Armour", "Evasion", "EnergyShield", "Ward"];

fn set_stat(env: &mut Env, out: &mut CalcOutput, key: &str, value: f64) {
    out.set(key, value);
    env.db.state.set_stat(key, value);
}

/// `<Defence>On<slot>` and `<Defence>OnAllArmourItems`.
pub(super) fn item_armour_stats(env: &mut Env, out: &mut CalcOutput) {
    let mods = BodyArmourMods {
        double_body: env.db.flag(&["DoubleBodyArmourDefence"], &cfg()),
        unbreakable: env.db.flag(&["Unbreakable"], &cfg()),
        iron_reflexes: env.db.flag(&["IronReflexes"], &cfg()),
    };
    let mut totals = [0.0; 4];
    let slots = env.gear.slots.clone();
    for slot in &slots {
        let values = slot_defences(slot, &mods);
        for (i, (raw, value)) in values.into_iter().enumerate() {
            if raw > 0.0 {
                totals[i] += raw;
                set_stat(env, out, &format!("{}On{}", KINDS[i], slot.slot), value);
            }
        }
        let lowest = values[0].1.min(values[1].1);
        let low_key = format!("LowestOfArmourAndEvasionOn{}", slot.slot);
        set_stat(env, out, &low_key, lowest);
    }
    for (kind, total) in KINDS.into_iter().zip(totals) {
        if total > 0.0 {
            set_stat(env, out, &format!("{kind}OnAllArmourItems"), total);
        }
    }
}
