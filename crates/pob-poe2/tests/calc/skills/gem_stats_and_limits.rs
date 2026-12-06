//! Gem level and quality, minion limits, and low life outputs.

use serde_json::json;

use crate::common::{eval_build, fire_spell, gem_slot, skill_def};

#[test]
fn main_skill_reports_gem_level_and_quality() -> Result<(), String> {
    let skills = json!([fire_spell("Bolt", 10.0, 10.0)]);
    let out = eval_build(&skills, &json!([]), "", &gem_slot("Bolt", false), "")?;
    assert_eq!(out.flag("GemHasLevel"), Some(true));
    assert_eq!(out.number("GemLevel"), Some(1.0));
    assert_eq!(out.number("GemQuality"), Some(0.0));
    Ok(())
}

#[test]
fn minion_skill_without_limit_modifier_has_zero_limit() -> Result<(), String> {
    let wolves = skill_def(
        "WolfPackPlayer",
        Some(1.0),
        &["Spell"],
        &["spell"],
        &json!([]),
    );
    let out = eval_build(
        &json!([wolves]),
        &json!([]),
        "",
        &gem_slot("WolfPackPlayer", false),
        "",
    )?;
    assert_eq!(out.number("WolfLimit"), Some(0.0));
    Ok(())
}

#[test]
fn low_life_caps_recoverable_life() -> Result<(), String> {
    let low = r#"<Input name="conditionLowLife" boolean="true"/>"#;
    let capped = eval_build(&json!([]), &json!([]), "", "", low)?;
    assert_eq!(capped.flag("CappingLife"), Some(true));
    let normal = eval_build(&json!([]), &json!([]), "", "", "")?;
    assert_eq!(normal.flag("CappingLife"), None);
    Ok(())
}
