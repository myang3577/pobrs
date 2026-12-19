//! Weapon, shield, and off hand conditions (`CalcPerform.lua:262`).

use pob_core::mod_db::{ModDB, ModFlags};

use crate::calc::gear::SlotItem;
use crate::calc::weapon::{self, WeaponData};

pub(in crate::calc) fn apply(db: &mut ModDB<'_>, gear: &[SlotItem]) {
    let slot = |name: &str| gear.iter().find(|item| item.slot == name);
    let main = slot("Weapon 1").and_then(|item| item.weapon.as_ref());
    let off = slot("Weapon 2");
    let shield = off.is_some_and(|item| item.item_type == "Shield");
    db.state.set_condition("UsingShield", shield);
    db.state.set_condition("OffHandIsEmpty", off.is_none());
    db.state.set_condition("Unarmed", main.is_none());
    let both_hands = slot("Weapon 1").and_then(|item| item.off_weapon.as_ref());
    let off_weapon = both_hands.or_else(|| off.and_then(|item| item.weapon.as_ref()));
    for weapon in [main, off_weapon].into_iter().flatten() {
        set_type_conditions(db, weapon);
    }
    if let (Some(main), Some(off)) = (main, off_weapon) {
        set_dual_wielding(db, main, off);
    }
    let counts_as_all = [main, off_weapon]
        .into_iter()
        .flatten()
        .any(|w| w.counts_as_all_1h);
    if counts_as_all {
        for kind in ["Axe", "Sword", "Dagger", "Mace", "Claw"] {
            db.state.set_condition(&format!("Using{kind}"), true);
        }
    }
    db.state.set_condition(
        "WieldingDifferentWeaponTypes",
        counts_as_all || weapon::wields_different_one_handed(main, off_weapon),
    );
}

fn set_type_conditions(db: &mut ModDB<'_>, weapon: &WeaponData) {
    let Some((flag, one_hand, melee)) = weapon::type_info(&weapon.item_type) else {
        return;
    };
    db.state
        .set_condition(&format!("Using{}", flag_name(flag)), true);
    if melee {
        db.state.set_condition("UsingMeleeWeapon", true);
    }
    let hands = if one_hand {
        "UsingOneHandedWeapon"
    } else {
        "UsingTwoHandedWeapon"
    };
    db.state.set_condition(hands, true);
}

fn set_dual_wielding(db: &mut ModDB<'_>, main: &WeaponData, off: &WeaponData) {
    db.state.set_condition("DualWielding", true);
    let both = |kind: &str| {
        [main, off]
            .iter()
            .all(|w| w.item_type.ends_with(kind) || w.counts_as_all_1h)
    };
    db.state.set_condition("DualWieldingClaws", both("Claw"));
    db.state
        .set_condition("DualWieldingDaggers", both("Dagger"));
}

fn flag_name(flag: ModFlags) -> &'static str {
    [
        (ModFlags::AXE, "Axe"),
        (ModFlags::BOW, "Bow"),
        (ModFlags::CLAW, "Claw"),
        (ModFlags::DAGGER, "Dagger"),
        (ModFlags::MACE, "Mace"),
        (ModFlags::STAFF, "Staff"),
        (ModFlags::SWORD, "Sword"),
        (ModFlags::WAND, "Wand"),
    ]
    .into_iter()
    .find_map(|(f, name)| (f == flag).then_some(name))
    .unwrap_or("Unarmed")
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::calc::weapon::WeaponData;

    fn weapon_item(slot: &str, item_type: &str, counts_as_all_1h: bool) -> SlotItem {
        SlotItem {
            slot: slot.to_owned(),
            name: String::new(),
            item_type: item_type.to_owned(),
            defenses: None,
            weapon: Some(WeaponData {
                item_type: item_type.to_owned(),
                damage: [(0.0, 0.0); 5],
                attack_rate: 1.0,
                attack_speed_inc: 0.0,
                crit_chance: 5.0,
                range: None,
                range_bonus: 0.0,
                counts_as_all_1h,
            }),
            off_weapon: None,
            abyssal_sockets: 0,
            sockets: Vec::new(),
            req: [0.0; 3],
        }
    }

    fn conditions(gear: &[SlotItem]) -> HashMap<String, bool> {
        let mut db = ModDB::new();
        apply(&mut db, gear);
        db.state.conditions.clone()
    }

    fn set(conditions: &HashMap<String, bool>, name: &str) -> bool {
        conditions.get(name).copied().unwrap_or(false)
    }

    #[test]
    fn off_hand_weapon_sets_hand_and_melee_conditions() {
        let off_hand_claw = conditions(&[weapon_item("Weapon 2", "Claw", false)]);
        assert!(set(&off_hand_claw, "UsingClaw"));
        assert!(set(&off_hand_claw, "UsingMeleeWeapon"));
        assert!(set(&off_hand_claw, "UsingOneHandedWeapon"));
        assert!(!set(&off_hand_claw, "UsingTwoHandedWeapon"));
    }

    #[test]
    fn varunastra_counts_toward_dual_wielding_claws_and_daggers() {
        let varunastra = conditions(&[
            weapon_item("Weapon 1", "One Handed Sword", true),
            weapon_item("Weapon 2", "Claw", false),
        ]);
        assert!(set(&varunastra, "DualWielding"));
        assert!(set(&varunastra, "DualWieldingClaws"));
        assert!(!set(&varunastra, "DualWieldingDaggers"));
        assert!(set(&varunastra, "UsingDagger"));

        let mixed = conditions(&[
            weapon_item("Weapon 1", "Dagger", false),
            weapon_item("Weapon 2", "Claw", false),
        ]);
        assert!(!set(&mixed, "DualWieldingClaws"));
        assert!(!set(&mixed, "DualWieldingDaggers"));
    }
}
