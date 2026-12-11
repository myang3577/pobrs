//! `UsingShield` and `UsingFocus` set by the item in the off-hand slot.

use crate::common::{SHIELD_ITEMS, eval_build, shield_bases};
use serde_json::{Value, json};

const CONFIG: &str = r#"<Input name="customMods" string="+100 to maximum Life while holding a Shield&#10;+200 to maximum Life while holding a Focus"/>"#;

const FOCUS_ITEMS: &str = "<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: NORMAL\nTest Focus</Item>\
    <ItemSet id=\"1\"><Slot name=\"Weapon 2\" itemId=\"1\"/></ItemSet></Items>";

fn focus_bases() -> Value {
    json!([{
        "implicit_mod_types": [],
        "name": "Test Focus", "item_type": "Focus", "tags": [], "req_level": 1,
        "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false,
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
