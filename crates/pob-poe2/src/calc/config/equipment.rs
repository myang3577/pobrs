//! Conditions that the equipment of an actor gives (`CalcPerform.lua:338-440`).

use pob_core::mod_db::{EvalConfig, ModStore};

use crate::calc::setup::Env;

/// Type of an empty hand.
const UNARMED: &str = "None";

/// Whether a weapon type needs both hands (`data.weaponTypeInfo`).
fn is_two_handed(weapon: &str) -> bool {
    weapon.starts_with("Two Hand ")
        || matches!(
            weapon,
            "Bow" | "Crossbow" | "Staff" | "Warstaff" | "Talisman" | "Trap" | "Fishing Rod"
        )
}

/// Conditions of an actor with a weapon of the type `weapon` in one hand.
pub(in crate::calc) fn weapon_conditions(weapon: &str) -> Vec<String> {
    if weapon == UNARMED {
        return vec!["Unarmed".to_owned()];
    }
    let name = weapon
        .strip_prefix("One Hand ")
        .or_else(|| weapon.strip_prefix("Two Hand "))
        .unwrap_or(weapon);
    let mut conditions = vec![format!("Using{name}")];
    if !matches!(weapon, "Bow" | "Crossbow" | "Wand" | "Trap") {
        conditions.push("UsingMeleeWeapon".to_owned());
    }
    let hands = if is_two_handed(weapon) {
        "UsingTwoHandedWeapon"
    } else {
        "UsingOneHandedWeapon"
    };
    conditions.push(hands.to_owned());
    conditions
}

/// Sets the conditions of the equipment of the player.
pub(in crate::calc) fn apply(env: &mut Env) {
    let gear = &env.gear;
    let main = gear.weapon.as_ref().map(|weapon| weapon.kind.as_str());
    let off = gear.offhand.as_ref().map(|weapon| weapon.kind.as_str());
    let has = |slot: &str| gear.slots.iter().any(|piece| piece.slot == slot);
    let mut conditions = weapon_conditions(main.unwrap_or(UNARMED));
    let mut add = |condition: &str| conditions.push(condition.to_owned());
    if main.is_some() {
        add("UsingMartialWeapon");
    } else if !gear.off_hand_item && !has("Gloves") {
        add("Unencumbered");
    }
    if !gear.off_hand_item {
        add("OffHandIsEmpty");
    }
    for slot in ["Helmet", "Body Armour", "Gloves", "Boots"] {
        if has(slot) {
            add(&format!("Using{slot}"));
        }
    }
    if let Some(off) = off {
        add("DualWielding");
        let main = main.unwrap_or(UNARMED);
        if main != off && !is_two_handed(main) && !is_two_handed(off) {
            add("WieldingDifferentWeaponTypes");
        }
        conditions.extend(weapon_conditions(off));
    } else if env.db.get_condition("HollowPalm", &EvalConfig::default()) {
        add("DualWielding");
    }
    for condition in conditions {
        env.db.state.set_condition(&condition, true);
    }
}
