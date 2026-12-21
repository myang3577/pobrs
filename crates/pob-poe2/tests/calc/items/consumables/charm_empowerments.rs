//! Wildwood Empowerments of the equipped charms (`CalcSetup.lua:1806-1830`).

use serde_json::json;

use crate::common::builders::{num, silver_charm};
use crate::common::eval_build_with_data;
use crate::items::equipment_and_skill_gates::plain_base;

/// Fire resistance with a body armour with `line` and an inactive Ruby Charm.
fn fire_resist(line: &str) -> Result<f64, String> {
    let mut charm = silver_charm();
    charm["name"] = json!("Ruby Charm");
    let data = json!({
        "bases": [plain_base("Test Robe", "Body Armour"), charm],
        "charm_empowerments": {"ruby charm": ["+20% to Fire Resistance", "5% less Fire Damage taken"]},
        "gems": [], "skills": []
    });
    let items = format!(
        "<Items activeItemSet=\"1\">\
         <Item id=\"1\">Rarity: RARE\nA\nTest Robe\nImplicits: 0\n{line}</Item>\
         <Item id=\"2\">Rarity: NORMAL\nRuby Charm</Item>\
         <ItemSet id=\"1\"><Slot name=\"Body Armour\" itemId=\"1\"/>\
         <Slot name=\"Charm 1\" itemId=\"2\" active=\"false\"/></ItemSet></Items>"
    );
    let config = r#"<Input name="customMods" string="Has 1 Charm Slot"/>"#;
    let out = eval_build_with_data(&data, &items, "", config)?;
    num(&out, "FireResist")
}

#[test]
fn wildwood_empowerments_grant_the_bonuses_of_equipped_charms() -> Result<(), String> {
    let without = fire_resist("+1 to Strength")?;
    let with = fire_resist("Grants Wildwood Empowerment bonuses based on your Charms")?;
    assert_eq!(with - without, 20.0);
    Ok(())
}
