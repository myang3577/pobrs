//! Variant lines of the equipped unique items.

use crate::common::builders::num;
use crate::common::eval_build;
use crate::items::equipment_and_skill_gates::plain_base;
use serde_json::json;

#[test]
fn duplicate_mageblood_variants_stack_legacy_bonuses() -> Result<(), String> {
    let bases = json!([plain_base("Utility Belt", "Belt")]);
    let belt = "<Items activeItemSet=\"1\">\
        <Item id=\"1\">Rarity: UNIQUE\nMageblood\nUtility Belt\n\
        Version: Pre 1.0.0\nVersion: Current\nSelected Version: 2\n\
        Has Alt Variant: true\nSelected Variant: 1\nSelected Alt Variant: 1\n\
        Allow Duplicate Variants: true\n\
        Variant: Legacy of Amethyst\nVariant: Legacy of Ruby\n\
        Implicits: 2\n{version:1}Has 3 Charm Slots\n{version:2}Has 2 Charm Slots\n\
        All Mage's Legacies have 50% increased effect per duplicate Mage's Legacy you have\n\
        {variant:1}Legacy of Amethyst\n{variant:2}Legacy of Ruby</Item>\
        <ItemSet id=\"1\"><Slot name=\"Belt\" itemId=\"1\"/></ItemSet></Items>";
    let empty = eval_build(&json!([]), &bases, "", "", "")?;
    let equipped = eval_build(&json!([]), &bases, belt, "", "")?;
    // Two Amethyst legacies (1 duplicate -> +50% effect): floor(45 * 1.5) = 67.
    let delta = num(&equipped, "ChaosResist")? - num(&empty, "ChaosResist")?;
    assert!((delta - 67.0).abs() < 1e-6, "got delta {delta}");
    Ok(())
}
