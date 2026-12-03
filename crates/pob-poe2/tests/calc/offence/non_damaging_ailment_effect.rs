//! Chill and shock magnitude modifiers that need a critical hit count towards the non-damaging
//! ailment effect modifier only when the skill hits and can bleed or poison.

use serde_json::{Value, json};

use crate::common::builders::{mod_json, num};
use crate::common::{eval_simple, gem_slot, skill_with_stat_map};

fn magnitude_skill(ailment: &str, element: &str, hits: bool) -> Value {
    let crit_condition = json!([{ "type": "Condition", "var": "CriticalStrike" }]);
    let map = json!({
        "ailment_magnitude": {
            "mods": [mod_json(
                &format!("Enemy{ailment}Magnitude"), "INC", &Value::Null, &crit_condition,
            )],
            "groups": [], "div": null, "mult": null, "value": null, "base": null,
            "skill_flag": null
        }
    });
    let types: &[&str] = if hits {
        &["Spell", "ChillingArea", "Damage"]
    } else {
        &["Spell", "ChillingArea"]
    };
    skill_with_stat_map(
        "AilmentNova",
        Some(1.0),
        types,
        &["spell"],
        &json!([
            { "key": format!("min_{element}"), "value": 1000.0 },
            { "key": format!("max_{element}"), "value": 1000.0 },
            { "key": "ailment_magnitude", "value": 20.0 }
        ]),
        &map,
    )
}

fn effect_mod(ailment: &str, element: &str, hits: bool) -> Result<f64, String> {
    let skills = json!([magnitude_skill(ailment, element, hits)]);
    let out = eval_simple(&skills, &gem_slot("AilmentNova", false), "")?;
    num(&out, &format!("{ailment}EffectMod"))
}

#[test]
fn magnitude_from_critical_hits_counts_towards_the_chill_effect_modifier() -> Result<(), String> {
    assert!((effect_mod("Chill", "fire", true)? - 1.2).abs() < 1e-9);
    Ok(())
}

#[test]
fn magnitude_from_critical_hits_counts_towards_the_shock_effect_modifier() -> Result<(), String> {
    assert!((effect_mod("Shock", "lightning", true)? - 1.2).abs() < 1e-9);
    Ok(())
}

#[test]
fn magnitude_from_critical_hits_is_ignored_when_the_skill_does_not_hit() -> Result<(), String> {
    assert!((effect_mod("Chill", "fire", false)? - 1.0).abs() < 1e-9);
    Ok(())
}
