//! Skills with a fixed time between hits use it for the hit rate and the DPS.

use crate::common::builders::num;
use crate::common::{eval_build, gem_slot, skill_with_stat_map};
use serde_json::json;

#[test]
fn hit_time_override_sets_hit_speed_and_total_dps() -> Result<(), String> {
    let skill = skill_with_stat_map(
        "StormTest",
        Some(1.0),
        &["Spell", "Damage", "Fire"],
        &["spell", "hit"],
        &json!([
            { "key": "min_fire", "value": 100.0 },
            { "key": "max_fire", "value": 100.0 },
            { "key": "hit_time", "value": 0.5 }
        ]),
        &json!({}),
    );
    let out = eval_build(
        &json!([skill]),
        &json!([]),
        "",
        &gem_slot("StormTest", false),
        "",
    )?;
    assert_eq!(num(&out, "HitTime")?, 0.5);
    assert_eq!(num(&out, "HitSpeed")?, 2.0);
    let dps = num(&out, "TotalDPS")?;
    let average = num(&out, "AverageDamage")?;
    assert!((dps - average * 2.0).abs() < 1e-6, "{dps} {average}");
    Ok(())
}
