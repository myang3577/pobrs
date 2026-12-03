//! Chill magnitude modifiers that need a critical hit count towards the non-damaging ailment
//! effect modifier.

use serde_json::{Value, json};

use crate::common::builders::{mod_json, num};
use crate::common::{eval_simple, gem_slot, skill_with_stat_map};

fn chilling_skill() -> Value {
    let crit_condition = json!([{ "type": "Condition", "var": "CriticalStrike" }]);
    let map = json!({
        "chill_magnitude": {
            "mods": [mod_json("EnemyChillMagnitude", "INC", &Value::Null, &crit_condition)],
            "groups": [], "div": null, "mult": null, "value": null, "base": null,
            "skill_flag": null
        }
    });
    skill_with_stat_map(
        "ChillingNova",
        Some(1.0),
        &["Spell", "ChillingArea"],
        &["spell"],
        &json!([{ "key": "chill_magnitude", "value": 20.0 }]),
        &map,
    )
}

#[test]
fn magnitude_from_critical_hits_counts_towards_the_chill_effect_modifier() -> Result<(), String> {
    let skills = json!([chilling_skill()]);
    let out = eval_simple(&skills, &gem_slot("ChillingNova", false), "")?;
    assert!((num(&out, "ChillEffectMod")? - 1.2).abs() < 1e-9);
    Ok(())
}
