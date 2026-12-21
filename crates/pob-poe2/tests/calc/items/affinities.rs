//! Affinity bonuses that need equipped items with a modifier of the affinity's tag
//! (`CalcSetup.lua:1781-1794`).

use serde_json::json;

use crate::common::builders::num;
use crate::common::eval_build_with_data;
use crate::items::equipment_and_skill_gates::plain_base;

/// Movement speed with a ring that grants Lesser Agility Affinity, and boots and gloves with the
/// `lines`.
fn movement_speed(lines: [&str; 2]) -> Result<f64, String> {
    let data = json!({
        "bases": [
            plain_base("Test Ring", "Ring"),
            plain_base("Test Boots", "Boots"),
            plain_base("Test Gloves", "Gloves")
        ],
        "affinities": {"lesser agility affinity": {"tag": "speed", "lines": [
            "4% increased Skill Speed",
            "2% increased Movement Speed",
            "8% increased Cooldown Recovery Rate"
        ]}},
        "gems": [], "skills": []
    });
    let [boots, gloves] = lines;
    let items = format!(
        "<Items activeItemSet=\"1\">\
         <Item id=\"1\">Rarity: RARE\nA\nTest Ring\nImplicits: 0\nGrants Lesser Agility Affinity</Item>\
         <Item id=\"2\">Rarity: RARE\nB\nTest Boots\nImplicits: 0\n{boots}</Item>\
         <Item id=\"3\">Rarity: RARE\nC\nTest Gloves\nImplicits: 0\n{gloves}</Item>\
         <ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"1\"/><Slot name=\"Boots\" itemId=\"2\"/>\
         <Slot name=\"Gloves\" itemId=\"3\"/></ItemSet></Items>"
    );
    let out = eval_build_with_data(&data, &items, "", "")?;
    num(&out, "MovementSpeedMod")
}

#[test]
fn affinity_bonuses_need_items_with_the_affinity_tag() -> Result<(), String> {
    let untagged = "+1 to Strength";
    let tagged = "{tags:speed}+1 to Strength";
    assert_eq!(movement_speed([untagged, untagged])?, 1.0);
    // The first tagged item grants the skill speed bonus, the second the movement speed bonus.
    assert_eq!(movement_speed([tagged, untagged])?, 1.0);
    assert!((movement_speed([tagged, tagged])? - 1.02).abs() < 1e-9);
    // An item counts once for each tag, not once for each line with the tag.
    assert_eq!(
        movement_speed([&format!("{tagged}\n{tagged}"), untagged])?,
        1.0
    );
    Ok(())
}
