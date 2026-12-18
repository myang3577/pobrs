//! The modifier of the attribute requirements of Martial Weapons.

use crate::common::builders::num;
use crate::common::calcs_output;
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
    // The wording applies to weapons only, not to armour or gems.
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
