//! Skills that generate remnants output the remnant effect modifier.

use serde_json::{Value, json};

use crate::common::builders::{mod_json, num};
use crate::common::{eval_simple, gem_slot, skill_with_stat_map};

fn remnant_skill(types: &[&str]) -> Value {
    let map = json!({
        "remnant_effect": {
            "mods": [mod_json("RemnantEffect", "INC", &Value::Null, &json!([]))],
            "groups": [], "div": null, "mult": null, "value": null, "base": null,
            "skill_flag": null
        }
    });
    skill_with_stat_map(
        "Remnants",
        Some(1.0),
        types,
        &["spell"],
        &json!([{ "key": "remnant_effect", "value": 40.0 }]),
        &map,
    )
}

#[test]
fn remnant_generating_skill_outputs_the_remnant_effect_modifier() -> Result<(), String> {
    let skills = json!([remnant_skill(&["Spell", "GeneratesRemnants"])]);
    let out = eval_simple(&skills, &gem_slot("Remnants", false), "")?;
    assert!((num(&out, "RemnantEffectMod")? - 1.4).abs() < 1e-9);
    Ok(())
}

#[test]
fn other_skills_output_no_remnant_effect_modifier() -> Result<(), String> {
    let skills = json!([remnant_skill(&["Spell"])]);
    let out = eval_simple(&skills, &gem_slot("Remnants", false), "")?;
    assert!(num(&out, "RemnantEffectMod").is_err());
    Ok(())
}
