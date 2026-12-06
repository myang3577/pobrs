//! Gem level and quality, minion limits, totem life, and low life outputs.

use serde_json::json;

use crate::common::{eval_build, fire_spell, gem_slot, skill_def};
use crate::skills::skill_base_mods::base_mod;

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

#[test]
fn living_lightning_skill_reports_its_minion_limit() -> Result<(), String> {
    let mut skill = skill_def(
        "LivingLightningTest",
        Some(1.0),
        &["Spell"],
        &["spell"],
        &json!([]),
    );
    skill["stat_sets"][0]["base_mods"] =
        json!([base_mod("ActiveLivingLightningLimit", "BASE", 3.0)]);
    let out = eval_build(
        &json!([skill]),
        &json!([]),
        "",
        &gem_slot("LivingLightningTest", false),
        "",
    )?;
    assert_eq!(out.number("ActiveLivingLightningLimit"), Some(3.0));
    Ok(())
}

#[test]
fn totem_life_scales_the_ally_life_of_the_totem_level() -> Result<(), String> {
    let totem_life = |id: &str| -> Result<Option<f64>, String> {
        let skill = skill_def(
            id,
            Some(1.0),
            &["Spell", "SummonsTotem"],
            &["spell", "totem"],
            &json!([]),
        );
        let config = r#"<Input name="customMods" string="50% increased Totem Life"/>"#;
        let out = eval_build(
            &json!([skill]),
            &json!([]),
            "",
            &gem_slot(id, false),
            config,
        )?;
        Ok(out.number("TotemLife"))
    };
    // Level 1 ally life is 100. The Ancestral Warrior Totem has 20% more life.
    assert_eq!(totem_life("TotemTest")?, Some(150.0));
    assert_eq!(totem_life("AncestralWarriorTotemPlayer")?, Some(180.0));
    Ok(())
}
