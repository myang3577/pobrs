//! Jewels socketed into the jewel sockets of equipped items.

use serde_json::json;

use crate::common::builders::num;
use crate::common::eval_build;

const SPIRIT_JEWEL: &str = "Rarity: RARE\nTest Jewel\nTime-Lost Ruby\n+7 to Spirit";

/// Spirit of a build with a jewel in each listed slot. `parent_sockets` is the `Sockets:` text of
/// the item in `Weapon 1` and in `Weapon 1 Swap`.
fn spirit_with_jewels(
    parent_sockets: &str,
    jewel_slots: &[&str],
    second_set: bool,
) -> Result<f64, String> {
    let parent = format!("Rarity: RARE\nTest Staff\nLongstaff\n{parent_sockets}");
    let jewels = jewel_slots.iter().fold(String::new(), |acc, name| {
        acc + &format!("<Slot name=\"{name}\" itemId=\"3\"/>")
    });
    let items = format!(
        "<Items><Item id=\"1\">{parent}</Item><Item id=\"2\">{parent}</Item>\
         <Item id=\"3\">{SPIRIT_JEWEL}</Item>\
         <ItemSet id=\"1\" useSecondWeaponSet=\"{second_set}\">\
         <Slot name=\"Weapon 1\" itemId=\"1\"/><Slot name=\"Weapon 1 Swap\" itemId=\"2\"/>\
         {jewels}</ItemSet></Items>"
    );
    let out = eval_build(&json!([]), &json!([]), &items, "", "")?;
    num(&out, "Spirit")
}

#[test]
fn jewel_applies_only_up_to_the_socket_count_of_the_item() -> Result<(), String> {
    let slot = ["Weapon 1 Jewel Socket 2"];
    let without = spirit_with_jewels("Sockets: J", &slot, false)?;
    let with = spirit_with_jewels("Sockets: J J", &slot, false)?;
    assert_eq!(with - without, 7.0);
    Ok(())
}

#[test]
fn socket_lines_of_an_item_accumulate() -> Result<(), String> {
    let slot = ["Weapon 1 Jewel Socket 2"];
    let without = spirit_with_jewels("Sockets: J", &slot, false)?;
    let with = spirit_with_jewels("Sockets: J\nSockets: J", &slot, false)?;
    assert_eq!(with - without, 7.0);
    Ok(())
}

#[test]
fn jewel_of_the_inactive_weapon_set_does_not_apply() -> Result<(), String> {
    let first = ["Weapon 1 Jewel Socket 1"];
    let swap = ["Weapon 1 Swap Jewel Socket 1"];
    let base = spirit_with_jewels("Sockets: J", &[], false)?;
    assert_eq!(spirit_with_jewels("Sockets: J", &first, false)? - base, 7.0);
    assert_eq!(spirit_with_jewels("Sockets: J", &swap, false)? - base, 0.0);
    assert_eq!(spirit_with_jewels("Sockets: J", &first, true)? - base, 0.0);
    assert_eq!(spirit_with_jewels("Sockets: J", &swap, true)? - base, 7.0);
    Ok(())
}

#[test]
fn a_socket_restriction_allows_only_the_named_jewel_bases() {
    let raw = |text: &str| pob_core::build_xml::RawItem {
        id: 1,
        text: text.to_owned(),
        ..Default::default()
    };
    let ring = raw(
        "Rarity: UNIQUE\nTest Ring\nGold Ring\nSockets: J\nYou can only Socket Ruby Jewels in this item",
    );
    assert!(pob_poe2::calc::jewel_socket_accepts(&ring, "Ruby"));
    assert!(!pob_poe2::calc::jewel_socket_accepts(&ring, "Sapphire"));
    let plain = raw("Rarity: RARE\nTest Ring\nGold Ring\nSockets: J");
    assert!(pob_poe2::calc::jewel_socket_accepts(&plain, "Sapphire"));
}
