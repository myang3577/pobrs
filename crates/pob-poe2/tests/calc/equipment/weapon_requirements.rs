//! The modifier of the attribute requirements of Martial Weapons, and the requirements of melee
//! weapons that Strength satisfies (`CalcPerform.lua:2180-2183`).

use crate::common::builders::num;
use crate::common::calcs_output;
use crate::common::real_data::eval_real;
use serde_json::json;

fn weapon_requirements(mods: &str) -> Result<f64, String> {
    let config =
        format!(r#"<CustomModifierBlock title="Test" enabled="true">{mods}</CustomModifierBlock>"#);
    let out = calcs_output(&json!({}), "", "", &config)?;
    num(&out, "GlobalWeaponAttributeRequirements")
}

#[test]
fn martial_weapon_requirements_scale_with_the_wording() -> Result<(), String> {
    assert_eq!(weapon_requirements("")?, 1.0);
    let reduced = weapon_requirements("Martial Weapons have 20% reduced Attribute Requirements")?;
    assert!((reduced - 0.8).abs() < 1e-9, "{reduced}");
    let increased =
        weapon_requirements("Martial Weapons have 20% increased Attribute Requirements")?;
    assert!((increased - 1.2).abs() < 1e-9, "{increased}");
    // The wording applies to weapons only, not to armor or gems.
    let out = calcs_output(
        &json!({}),
        "",
        "",
        r#"<CustomModifierBlock title="Test" enabled="true">Martial Weapons have 20% reduced Attribute Requirements</CustomModifierBlock>"#,
    )?;
    assert_eq!(num(&out, "GlobalItemAttributeRequirements")?, 1.0);
    assert_eq!(num(&out, "GlobalGemAttributeRequirements")?, 1.0);
    Ok(())
}

/// A Quarterstaff that needs 68 Dexterity, a ring with 200 Strength, and gloves.
fn items(gloves: &str) -> String {
    format!(
        "<Items activeItemSet=\"1\">\
            <Item id=\"1\">Rarity: NORMAL\nSmooth Quarterstaff</Item>\
            <Item id=\"2\">{gloves}</Item>\
            <Item id=\"3\">Rarity: RARE\nStrong Ring\nIron Ring\n+200 to Strength</Item>\
            <ItemSet id=\"1\"><Slot name=\"Weapon 1\" itemId=\"1\"/>\
                <Slot name=\"Gloves\" itemId=\"2\"/><Slot name=\"Ring 1\" itemId=\"3\"/></ItemSet>\
        </Items>"
    )
}

/// The base type of a Quarterstaff is `Staff`, a melee weapon type. With Jarngreipr, Strength
/// satisfies its Dexterity requirement.
#[test]
fn strength_satisfies_the_requirements_of_a_quarterstaff() -> Result<(), String> {
    let plain = eval_real("", &items("Rarity: NORMAL\nRingmail Gauntlets"), "", "")?;
    assert_eq!(num(&plain, "ReqDex")?, 68.0);
    let jarngreipr = "Rarity: UNIQUE\nJarngreipr\nRingmail Gauntlets\n\
        Strength can satisfy other Attribute Requirements of Melee Weapons and Melee Skills";
    let out = eval_real("", &items(jarngreipr), "", "")?;
    assert!(num(&out, "Str")? >= 200.0);
    assert!(num(&out, "ReqDex")? < 68.0);
    Ok(())
}
