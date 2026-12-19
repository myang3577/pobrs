//! `DamageGainIsOnlyCold` makes all damage gained as another type be gained as cold.

use serde_json::{Value, json};

use crate::common::builders::{mod_json, num};
use crate::common::{eval_simple, gem_slot, skill_with_stat_map};

fn map_of(name: &str, mod_type: &str, value: &Value) -> Value {
    json!({
        "mods": [mod_json(name, mod_type, value, &json!([]))],
        "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
    })
}

fn gain_skill(only_cold: bool) -> Value {
    let mut stats = vec![
        json!({ "key": "min_fire", "value": 100.0 }),
        json!({ "key": "max_fire", "value": 100.0 }),
        json!({ "key": "gain_lightning", "value": 50.0 }),
    ];
    let mut map =
        json!({ "gain_lightning": map_of("DamageGainAsLightning", "BASE", &Value::Null) });
    if only_cold {
        stats.push(json!({ "key": "only_cold", "value": 1.0 }));
        map["only_cold"] = map_of("DamageGainIsOnlyCold", "FLAG", &json!(true));
    }
    skill_with_stat_map(
        "GainBolt",
        Some(1.0),
        &["Spell", "Damage", "Fire"],
        &["spell", "hit"],
        &json!(stats),
        &map,
    )
}

fn stored_hits(only_cold: bool) -> Result<(f64, f64), String> {
    let config = r#"<Input name="enemyIsBoss" string="None"/>"#;
    let out = eval_simple(
        &json!([gain_skill(only_cold)]),
        &gem_slot("GainBolt", false),
        config,
    )?;
    Ok((
        num(&out, "LightningStoredHitAvg")?,
        num(&out, "ColdStoredHitAvg").unwrap_or(0.0),
    ))
}

#[test]
fn damage_gained_as_another_type_is_gained_as_cold_when_only_cold() -> Result<(), String> {
    assert_eq!(stored_hits(false)?, (50.0, 0.0));
    assert_eq!(stored_hits(true)?, (0.0, 50.0));
    Ok(())
}
