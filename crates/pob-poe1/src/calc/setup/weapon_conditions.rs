//! Weapon, shield, and off hand conditions (`CalcPerform.lua:262`).

use pob_core::mod_db::{ModDB, ModFlags};

use crate::calc::gear::SlotItem;
use crate::calc::weapon;

pub(super) fn apply(db: &mut ModDB<'_>, gear: &[SlotItem]) {
    let slot = |name: &str| gear.iter().find(|item| item.slot == name);
    let main = slot("Weapon 1").and_then(|item| item.weapon.as_ref());
    let off = slot("Weapon 2");
    let shield = off.is_some_and(|item| item.item_type == "Shield");
    db.state.set_condition("UsingShield", shield);
    db.state.set_condition("OffHandIsEmpty", off.is_none());
    db.state.set_condition("Unarmed", main.is_none());
    if let Some((flag, one_hand, melee)) = main.and_then(|w| weapon::type_info(&w.item_type)) {
        db.state
            .set_condition(&format!("Using{}", flag_name(flag)), true);
        db.state.set_condition("UsingMeleeWeapon", melee);
        db.state.set_condition(
            if one_hand {
                "UsingOneHandedWeapon"
            } else {
                "UsingTwoHandedWeapon"
            },
            true,
        );
        let dual = off.is_some_and(|item| item.weapon.is_some());
        db.state.set_condition("DualWielding", dual);
    }
    let off_weapon = off.and_then(|item| item.weapon.as_ref());
    if let Some((flag, ..)) = off_weapon.and_then(|w| weapon::type_info(&w.item_type)) {
        db.state
            .set_condition(&format!("Using{}", flag_name(flag)), true);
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
