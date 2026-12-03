//! Aura skills output the aura effect modifier: aura effect and magnitude.

use serde_json::{Value, json};

use crate::common::builders::{mod_json, num};
use crate::common::{eval_simple, gem_slot, skill_with_stat_map};

fn aura_skill(types: &[&str]) -> Value {
    let entry = |name: &str| {
        json!({
            "mods": [mod_json(name, "INC", &Value::Null, &json!([]))],
            "groups": [], "div": null, "mult": null, "value": null, "base": null,
            "skill_flag": null
        })
    };
    skill_with_stat_map(
        "TestAura",
        Some(1.0),
        types,
        &["spell"],
        &json!([
            { "key": "aura_effect", "value": 20.0 },
            { "key": "magnitude", "value": 50.0 }
        ]),
        &json!({ "aura_effect": entry("AuraEffect"), "magnitude": entry("Magnitude") }),
    )
}

#[test]
fn aura_skill_outputs_the_aura_effect_and_magnitude_modifier() -> Result<(), String> {
    let skills = json!([aura_skill(&["Spell", "Aura"])]);
    let out = eval_simple(&skills, &gem_slot("TestAura", false), "")?;
    assert!((num(&out, "AuraEffectMod")? - 1.8).abs() < 1e-9);
    Ok(())
}

#[test]
fn other_skills_output_no_aura_effect_modifier() -> Result<(), String> {
    let skills = json!([aura_skill(&["Spell"])]);
    let out = eval_simple(&skills, &gem_slot("TestAura", false), "")?;
    assert!(num(&out, "AuraEffectMod").is_err());
    Ok(())
}
