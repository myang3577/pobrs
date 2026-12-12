//! Item in the off-hand slot: the conditions that it sets, and the main hand that it needs.

use super::equipment_and_skill_gates::plain_base;
use crate::common::{SHIELD_ITEMS, eval_build, shield_bases};
use serde_json::{Value, json};

const CONFIG: &str = r#"<Input name="customMods" string="+100 to maximum Life while holding a Shield&#10;+200 to maximum Life while holding a Focus"/>"#;

const FOCUS_ITEMS: &str = "<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: NORMAL\nTest Focus</Item>\
    <ItemSet id=\"1\"><Slot name=\"Weapon 2\" itemId=\"1\"/></ItemSet></Items>";

fn focus_bases() -> Value {
    json!([{
        "implicit_mod_types": [],
        "name": "Test Focus", "item_type": "Focus", "tags": [], "req_level": 1,
        "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false,
        "armour": {
            "armour_min": 0.0, "armour_max": 0.0, "evasion_min": 0.0, "evasion_max": 0.0,
            "energy_shield_min": 10.0, "energy_shield_max": 10.0, "ward_min": 0.0,
            "ward_max": 0.0, "block_chance": 0.0, "movement_penalty": 0.0
        }
    }])
}

fn life(bases: &Value, items: &str) -> Result<f64, String> {
    let out = eval_build(&json!([]), bases, items, "", CONFIG)?;
    out.number("Life").ok_or_else(|| "missing Life".to_owned())
}

#[test]
fn offhand_item_type_gates_shield_and_focus_conditioned_modifiers() -> Result<(), String> {
    let none = life(&json!([]), "")?;
    // Increased maximum Life scales both gains, so compare the gains with each other.
    let shield_gain = life(&shield_bases(), SHIELD_ITEMS)? - none;
    let focus_gain = life(&focus_bases(), FOCUS_ITEMS)? - none;
    assert!(
        shield_gain >= 100.0,
        "a shield enables only the Shield line"
    );
    assert_eq!(
        focus_gain,
        2.0 * shield_gain,
        "a focus enables only the Focus line"
    );
    Ok(())
}

/// Mana of a build with a bow and, in the off hand, a wand of `+100 to maximum Mana`.
fn bow_and_wand_mana(wand_slot: &str, config: &str) -> Result<f64, String> {
    let items = format!(
        "<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: NORMAL\nTest Bow</Item>\
         <Item id=\"2\">Rarity: RARE\nDoom Song\nTest Wand\nImplicits: 0\n\
         +100 to maximum Mana</Item><ItemSet id=\"1\"><Slot name=\"Weapon 1\" itemId=\"1\"/>\
         {wand_slot}</ItemSet></Items>"
    );
    let bases = json!([
        plain_base("Test Bow", "Bow"),
        plain_base("Test Wand", "Wand")
    ]);
    let config = format!("<Input name=\"customMods\" string=\"{config}\"/>");
    let out = eval_build(&json!([]), &bases, &items, "", &config)?;
    out.number("Mana").ok_or_else(|| "missing Mana".to_owned())
}

#[test]
fn a_wand_beside_a_bow_needs_arcane_archery() -> Result<(), String> {
    const WAND: &str = r#"<Slot name="Weapon 2" itemId="2"/>"#;
    const ARCANE_ARCHERY: &str = "You can equip a Wand while wielding a Bow";
    let bow_only = bow_and_wand_mana("", "")?;
    assert_eq!(bow_and_wand_mana(WAND, "")?, bow_only);
    let gain = bow_and_wand_mana(WAND, ARCANE_ARCHERY)? - bow_only;
    assert!(gain >= 100.0, "{gain}");
    Ok(())
}
