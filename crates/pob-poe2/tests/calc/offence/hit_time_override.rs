//! Skills with a fixed time between hits use it for the hit rate and the DPS.

use crate::common::builders::num;
use crate::common::{eval_build, gem_slot, skill_with_stat_map};
use serde_json::json;

fn fire_spell_with_extra(
    id: &str,
    extra: (&str, f64),
    stat_map: &serde_json::Value,
) -> serde_json::Value {
    skill_with_stat_map(
        id,
        Some(1.0),
        &["Spell", "Damage", "Fire"],
        &["spell", "hit"],
        &json!([
            { "key": "min_fire", "value": 100.0 },
            { "key": "max_fire", "value": 100.0 },
            { "key": extra.0, "value": extra.1 }
        ]),
        stat_map,
    )
}

#[test]
fn hit_time_override_sets_hit_speed_and_total_dps() -> Result<(), String> {
    let skill = fire_spell_with_extra("StormTest", ("hit_time", 0.5), &json!({}));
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

fn channelled_skill(id: &str) -> serde_json::Value {
    skill_with_stat_map(
        id,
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
    )
}

#[test]
fn channel_release_skills_use_the_channel_percent_as_hit_time_multiplier() -> Result<(), String> {
    for id in ["SnipePlayer", "GatheringStormPlayer", "PerfectStrikePlayer"] {
        let out =
            crate::common::eval_simple(&json!([channelled_skill(id)]), &gem_slot(id, false), "")?;
        assert_eq!(num(&out, "Speed")?, 1.0, "{id}");
        assert_eq!(num(&out, "HitTime")?, 1.33, "{id}");
        assert_eq!(num(&out, "ChannelTime")?, 1.33, "{id}");
        let dps = num(&out, "TotalDPS")?;
        assert!(
            (dps * 1.33 - num(&out, "AverageDamage")?).abs() < 1e-9,
            "{id}"
        );
    }
    Ok(())
}

#[test]
fn other_skills_with_a_channel_percent_keep_speed_based_dps() -> Result<(), String> {
    for id in ["PlasmaBlastPlayer", "OilBarragePlayer"] {
        let out =
            crate::common::eval_simple(&json!([channelled_skill(id)]), &gem_slot(id, false), "")?;
        assert!(out.number("HitTime").is_none(), "{id}");
        assert!(out.number("HitSpeed").is_none(), "{id}");
        let dps = num(&out, "TotalDPS")?;
        assert!(
            (dps - num(&out, "AverageDamage")? * num(&out, "Speed")?).abs() < 1e-9,
            "{id}"
        );
    }
    Ok(())
}

#[test]
fn time_override_returns_before_cooldown_and_server_tick_rate_clamps() -> Result<(), String> {
    let mut skill = fire_spell_with_extra(
        "FastOverrideTest",
        ("fixed_time", 0.02),
        &json!({ "fixed_time": crate::common::map_entry(
            "SkillData", "LIST", Some("timeOverride"), 0
        ) }),
    );
    // Cooldown (0.5s -> 2/s) and ServerTickRate (~30.303/s) would both cap 1 / 0.02 = 50/s.
    skill["levels"][0]["cooldown"] = json!(0.5);
    skill["skill_types"]
        .as_array_mut()
        .ok_or("expected skill types")?
        .push(json!("Cooldown"));
    let config = r#"<Input name="cooldownMode" string="AVERAGE"/>
        <Input name="customMods" string="Skills have 25% chance to not consume a Cooldown when used"/>"#;
    let out = crate::common::eval_simple(
        &json!([skill]),
        &gem_slot("FastOverrideTest", false),
        config,
    )?;
    assert!((num(&out, "Speed")? - 50.0).abs() < 1e-9);
    let cooldown = (0.5_f64 / 0.033).ceil() * 0.033;
    assert!((num(&out, "Cooldown")? - cooldown).abs() < 1e-9);
    assert!((num(&out, "EffectiveCooldown")? - cooldown * 0.75).abs() < 1e-9);
    Ok(())
}
