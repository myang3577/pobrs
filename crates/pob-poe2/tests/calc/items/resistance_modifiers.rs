//! Modifiers per equipped item with a resistance modifier.

use crate::common::builders::num;
use crate::common::eval_build;
use crate::items::equipment_and_skill_gates::plain_base;
use serde_json::json;

#[test]
fn items_with_a_resistance_modifier_count_once_each() -> Result<(), String> {
    let bases = json!([
        plain_base("Test Ring", "Ring"),
        plain_base("Test Amulet", "Amulet"),
        plain_base("Test Belt", "Belt")
    ]);
    let resists = |line: &str| -> Result<(f64, f64), String> {
        let items = format!(
            "<Items activeItemSet=\"1\">\
             <Item id=\"1\">Rarity: RARE\nA\nTest Ring\nImplicits: 1\n+5% to Lightning Resistance\n+30% to Lightning Resistance</Item>\
             <Item id=\"2\">Rarity: RARE\nB\nTest Amulet\nImplicits: 0\n+10% to all Elemental Resistances</Item>\
             <Item id=\"3\">Rarity: RARE\nC\nTest Belt\nImplicits: 0\n+13% to Chaos Resistance</Item>\
             <Item id=\"4\">Rarity: RARE\nD\nTest Ring\nImplicits: 0\n{line}</Item>\
             <ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"1\"/><Slot name=\"Amulet\" itemId=\"2\"/>\
             <Slot name=\"Belt\" itemId=\"3\"/><Slot name=\"Ring 2\" itemId=\"4\"/></ItemSet></Items>"
        );
        let out = eval_build(&json!([]), &bases, &items, "", "")?;
        Ok((num(&out, "FireResist")?, num(&out, "ColdResist")?))
    };
    let (fire, cold) = resists("+1 to Strength")?;
    let gained = resists(
        "+7% to Fire and Cold Resistances per Equipped Item with a Lightning Resistance Modifier",
    )?;
    assert_eq!(gained, (fire + 14.0, cold + 14.0));
    // The ring itself has a Fire Resistance modifier.
    let own = resists("+7% to Fire Resistance per Equipped Item with a Fire Resistance Modifier")?;
    assert_eq!(own, (fire + 14.0, cold));

    let count_cold = "+7% to Fire Resistance per Equipped Item with a Cold Resistance Modifier";
    let fire_with = |line: &str| resists(&format!("{count_cold}\n{line}")).map(|(fire, _)| fire);
    let alone = fire_with("+1 to Strength")?;
    // A modifier per filled socket counts. A modifier of your presence does not.
    assert_eq!(
        fire_with("+9% to Cold Resistance per Socket filled")?,
        alone + 7.0
    );
    let presence = "You and Allies in your Presence have +9% to Cold Resistance";
    assert_eq!(fire_with(presence)?, alone);
    Ok(())
}

#[test]
fn has_no_spirit_clears_base_spirit_of_item() -> Result<(), String> {
    let mut sceptre = plain_base("Omen Sceptre", "Sceptre");
    sceptre["spirit"] = json!(100.0);
    let bases = json!([sceptre]);
    let with_spirit = "<Items activeItemSet=\"1\">\
        <Item id=\"1\">Rarity: UNIQUE\nTest Sceptre\nOmen Sceptre\nImplicits: 0\n+10 to Strength</Item>\
        <ItemSet id=\"1\"><Slot name=\"Weapon 1\" itemId=\"1\"/></ItemSet></Items>";
    let no_spirit = "<Items activeItemSet=\"1\">\
        <Item id=\"1\">Rarity: UNIQUE\nTest Sceptre\nOmen Sceptre\nImplicits: 0\nHas no Spirit</Item>\
        <ItemSet id=\"1\"><Slot name=\"Weapon 1\" itemId=\"1\"/></ItemSet></Items>";
    let base_out = eval_build(&json!([]), &bases, with_spirit, "", "")?;
    let zero_out = eval_build(&json!([]), &bases, no_spirit, "", "")?;
    assert_eq!(num(&base_out, "Spirit")? - num(&zero_out, "Spirit")?, 100.0);
    Ok(())
}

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

#[test]
fn renamed_unique_title_maps_legacy_titles() {
    assert_eq!(
        pob_poe2::item::renamed_unique_title("The Dancing Mirage"),
        "Vow of Naoma"
    );
    assert_eq!(
        pob_poe2::item::renamed_unique_title("Aerisvane's Wings"),
        "Pledge of Absolution"
    );
    assert_eq!(
        pob_poe2::item::renamed_unique_title("Unchanged Unique"),
        "Unchanged Unique"
    );
}
