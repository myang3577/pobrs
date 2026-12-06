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

#[test]
fn channelled_hit_time_scales_the_interval_without_changing_action_speed() -> Result<(), String> {
    let skill = skill_with_stat_map(
        "ChannelledTest",
        Some(1.0),
        &["Channel", "Spell", "Damage"],
        &["spell", "hit"],
        &json!([
            { "key": "min_fire", "value": 100.0 },
            { "key": "max_fire", "value": 100.0 },
            { "key": "channel_multiplier", "value": 1.33 }
        ]),
        &json!({ "channel_multiplier": crate::common::map_entry(
            "SkillData", "LIST", Some("channelPercentOfAttackTime"), 0
        ) }),
    );
    let out = crate::common::eval_simple(&json!([skill]), &gem_slot("ChannelledTest", false), "")?;
    assert_eq!(num(&out, "Speed")?, 1.0);
    assert_eq!(num(&out, "HitTime")?, 1.33);
    assert!((num(&out, "TotalDPS")? * 1.33 - num(&out, "AverageDamage")?).abs() < 1e-9);
    Ok(())
}
