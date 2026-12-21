//! Which `PoE` 1 item types take enchantments.

use pob_core::Game;

use super::TestResult;
use crate::build_state::items::craft::is_poe1_enchantable_type;
use crate::tests::game_data;

#[test]
fn every_poe1_weapon_type_takes_enchantments() -> TestResult {
    let data = game_data(Game::Poe1)?.data;
    assert!(data.weapon_types.contains_key("Fishing Rod"));
    for kind in data.weapon_types.keys() {
        assert!(is_poe1_enchantable_type(kind, Some(&data)), "{kind}");
    }
    assert!(is_poe1_enchantable_type("Body Armour", Some(&data)));
    assert!(!is_poe1_enchantable_type("Ring", Some(&data)));
    assert!(!is_poe1_enchantable_type(
        "Thrusting One Handed Sword",
        Some(&data)
    ));
    Ok(())
}
