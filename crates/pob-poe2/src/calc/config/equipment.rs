//! Conditions that the equipment of an actor gives (`CalcPerform.lua:338-440`).

use pob_core::mod_db::{EvalConfig, ModStore};

use crate::calc::items::Weapon;
use crate::calc::setup::Env;

/// Type of an empty hand.
const UNARMED: &str = "None";

/// Whether a hand holds no weapon: no weapon data, or the unarmed weapon data of a minion.
fn is_unarmed(weapon: Option<&Weapon>) -> bool {
    weapon.is_none_or(|weapon| weapon.kind == UNARMED)
}

/// Conditions of an actor with `weapon` in one hand, or unarmed when `weapon` is `None`.
pub(in crate::calc) fn weapon_conditions(weapon: Option<&Weapon>) -> Vec<String> {
    if is_unarmed(weapon) {
        return vec!["Unarmed".to_owned()];
    }
    let Some(kind) = weapon.and_then(|weapon| weapon.type_info.as_ref()) else {
        return Vec::new();
    };
    let mut conditions = vec![format!("Using{}", kind.flag)];
    if kind.melee {
        conditions.push("UsingMeleeWeapon".to_owned());
    }
    let hands = if kind.one_hand {
        "UsingOneHandedWeapon"
    } else {
        "UsingTwoHandedWeapon"
    };
    conditions.push(hands.to_owned());
    conditions
}

/// The type label of a hand that holds a one handed weapon or nothing (`data.weaponTypeInfo`:
/// `None` is one handed). `None` for a hand with a two handed weapon.
fn one_hand_label(weapon: Option<&Weapon>) -> Option<&str> {
    let Some(weapon) = weapon.filter(|_| !is_unarmed(weapon)) else {
        return Some(UNARMED);
    };
    let kind = weapon.type_info.as_ref().filter(|kind| kind.one_hand)?;
    Some(kind.label.as_deref().unwrap_or(&weapon.kind))
}

/// Sets the conditions of the equipment of the player.
pub(in crate::calc) fn apply(env: &mut Env) {
    let gear = &env.gear;
    let (main, off) = (gear.weapon.as_ref(), gear.offhand.as_ref());
    let has = |slot: &str| gear.slots.iter().any(|piece| piece.slot == slot);
    let mut conditions = weapon_conditions(main);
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
    if off.is_some() {
        add("DualWielding");
        if let (Some(main_label), Some(off_label)) = (one_hand_label(main), one_hand_label(off))
            && main_label != off_label
        {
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
