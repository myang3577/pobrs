//! Armour and evasion of the slots of the items and the global part.

use crate::common::builders::{armour_base, num};
use crate::common::{eval_build, fire_spell, gem_slot};
use serde_json::{Value, json};

/// An item base of `item_type` with `evasion` evasion.
fn evasion_base(name: &str, item_type: &str, evasion: f64) -> Value {
    armour_base(name, item_type, [0.0, evasion, 0.0, 0.0])
}

#[test]
fn the_slots_are_added_before_the_global_part() -> Result<(), String> {
    // Upstream adds the slots, then the global part (`CalcDefence.lua:1445-1453`). With the 7
    // evasion of the character and 15% increased evasion, 214 * 1.15 + 309 * 1.15 + 7 * 1.15 is
    // 609.4999… in that order, and rounds to 609. With the global part first, it is 610.
    let bases = json!([
        evasion_base("Test Gloves", "Gloves", 214.0),
        evasion_base("Test Coat", "Body Armour", 309.0),
    ]);
    let items = "<Items activeItemSet=\"1\">\
        <Item id=\"1\">Rarity: NORMAL\nTest Gloves</Item>\
        <Item id=\"2\">Rarity: NORMAL\nTest Coat</Item>\
        <ItemSet id=\"1\"><Slot name=\"Body Armour\" itemId=\"2\"/>\
        <Slot name=\"Gloves\" itemId=\"1\"/></ItemSet></Items>";
    let mods = "15% increased Evasion Rating";
    let config = format!(r#"<Input name="customMods" string="{mods}"/>"#);
    let spell = fire_spell("Bolt", 1.0, 1.0);
    let out = eval_build(
        &json!([spell]),
        &bases,
        items,
        &gem_slot("Bolt", false),
        &config,
    )?;
    assert_eq!(num(&out, "Evasion")?, 609.0);
    Ok(())
}
