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

fn channeled_skill(id: &str) -> serde_json::Value {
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
            crate::common::eval_simple(&json!([channeled_skill(id)]), &gem_slot(id, false), "")?;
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
            crate::common::eval_simple(&json!([channeled_skill(id)]), &gem_slot(id, false), "")?;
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

fn attack_with_time_override(
    id: &str,
    time_override: f64,
    cooldown: f64,
    show_average: bool,
) -> serde_json::Value {
    let mut constants = vec![
        json!({ "key": "min_phys", "value": 100.0 }),
        json!({ "key": "max_phys", "value": 100.0 }),
        json!({ "key": "fixed_time", "value": time_override }),
    ];
    let mut stat_map = serde_json::Map::from_iter([(
        "fixed_time".to_owned(),
        crate::common::map_entry("SkillData", "LIST", Some("timeOverride"), 0),
    )]);
    if show_average {
        constants.push(json!({ "key": "show_avg", "value": 1.0 }));
        stat_map.insert(
            "show_avg".to_owned(),
            crate::common::map_entry("SkillData", "LIST", Some("showAverage"), 0),
        );
    }
    let mut skill = skill_with_stat_map(
        id,
        Some(1.0),
        &["Attack", "Damage", "Cooldown"],
        &["attack", "hit"],
        &serde_json::Value::Array(constants),
        &serde_json::Value::Object(stat_map),
    );
    skill["levels"][0]["cooldown"] = json!(cooldown);
    skill["stat_sets"][0]["base_mods"] = json!([
        { "name": "PoisonChance", "mod_type": "BASE", "value": 100.0, "flags": 0, "keyword_flags": 0, "tags": [] },
        { "name": "CannotBeEvaded", "mod_type": "FLAG", "value": 1.0, "flags": 0, "keyword_flags": 0, "tags": [] }
    ]);
    skill
}

#[test]
fn attack_time_override_keeps_reported_cooldown_and_uncapped_ailment_rate() -> Result<(), String> {
    let skill = attack_with_time_override("AttackOverrideTest", 0.14, 0.25, false);
    let config = r#"<Input name="cooldownMode" string="AVERAGE"/>
        <Input name="customMods" string="Skills have 25% chance to not consume a Cooldown when used"/>"#;
    let out = crate::common::eval_simple(
        &json!([skill]),
        &gem_slot("AttackOverrideTest", false),
        config,
    )?;

    let cooldown = (0.25_f64 / 0.033).ceil() * 0.033;
    assert!((num(&out, "Cooldown")? - cooldown).abs() < 1e-9);
    assert!((num(&out, "EffectiveCooldown")? - cooldown * 0.75).abs() < 1e-9);

    // Attack pass skips `pass.output.Cooldown`, so poison stack potential uses 1 / 0.14
    // (`PoisonDuration = 2.0` -> `2.0 / 0.14`) rather than `2.0 / cooldown`.
    let expected_potential = 2.0 / 0.14;
    let actual_potential = num(&out, "PoisonStackPotential")?;
    assert!(
        (actual_potential - expected_potential).abs() < 1e-9,
        "{actual_potential} vs {expected_potential}"
    );
    Ok(())
}

#[test]
fn time_override_with_cooldown_preserves_show_average() -> Result<(), String> {
    let attack = attack_with_time_override("AttackAverageOverride", 0.14, 0.25, true);
    let attack_out = crate::common::eval_simple(
        &json!([attack]),
        &gem_slot("AttackAverageOverride", false),
        "",
    )?;
    assert!(
        (num(&attack_out, "CombinedDPS")? - num(&attack_out, "AverageDamage")?).abs() < 1e-9,
        "attack showAverage was cleared: CombinedDPS={}, AverageDamage={}",
        num(&attack_out, "CombinedDPS")?,
        num(&attack_out, "AverageDamage")?
    );

    // Spells share `globalOutput.Cooldown` on the pass, yet `timeOverride` still skips
    // the normal speed branch where `showAverage` would be cleared.
    let mut spell = skill_with_stat_map(
        "SpellAverageOverride",
        Some(1.0),
        &["Spell", "Damage", "Fire", "Cooldown"],
        &["spell", "hit"],
        &json!([
            { "key": "min_fire", "value": 100.0 },
            { "key": "max_fire", "value": 100.0 },
            { "key": "fixed_time", "value": 0.14 },
            { "key": "show_avg", "value": 1.0 }
        ]),
        &json!({
            "fixed_time": crate::common::map_entry("SkillData", "LIST", Some("timeOverride"), 0),
            "show_avg": crate::common::map_entry("SkillData", "LIST", Some("showAverage"), 0)
        }),
    );
    spell["levels"][0]["cooldown"] = json!(0.25);
    let spell_out = crate::common::eval_simple(
        &json!([spell]),
        &gem_slot("SpellAverageOverride", false),
        "",
    )?;
    assert!(
        (num(&spell_out, "CombinedDPS")? - num(&spell_out, "AverageDamage")?).abs() < 1e-9,
        "spell showAverage was cleared: CombinedDPS={}, AverageDamage={}",
        num(&spell_out, "CombinedDPS")?,
        num(&spell_out, "AverageDamage")?
    );
    Ok(())
}

#[test]
fn own_attack_speed_final_adds_to_gem_attack_speed_multiplier() -> Result<(), String> {
    let eval_attack = |attack_speed_final: Option<f64>| -> Result<f64, String> {
        let mut skill = skill_with_stat_map(
            "BladeOfNightTest",
            None,
            &["Attack", "Melee"],
            &["attack", "melee", "hit"],
            &json!([]),
            &json!({}),
        );
        skill["levels"][0]["attack_speed_multiplier"] = json!(-20.0);
        if let Some(final_val) = attack_speed_final {
            skill["stat_sets"][0]["base_mods"] = json!([crate::active_skills::skill_data(
                "attackSpeedFinal",
                &json!(final_val)
            )]);
        }
        num(
            &crate::common::eval_simple(&json!([skill]), &gem_slot("BladeOfNightTest", false), "")?,
            "Speed",
        )
    };
    let normal = eval_attack(None)?;
    let ambushing = eval_attack(Some(40.0))?;
    // -20% gem multiplier + 40% own attackSpeedFinal = +20% (1.2 / 0.8 = 1.5, not 1.4).
    assert!((ambushing / normal - 1.2 / 0.8).abs() < 1e-6);
    Ok(())
}

#[test]
fn cast_time_override_on_attack_replaces_cast_time_when_overriding_attack_time()
-> Result<(), String> {
    let mut skill = skill_with_stat_map(
        "BloodWaveTest",
        Some(1.0),
        &["Attack", "Melee"],
        &["attack", "melee", "hit"],
        &json!([]),
        &json!({}),
    );
    skill["stat_sets"][0]["base_mods"] = json!([
        crate::active_skills::skill_data("castTimeOverridesAttackTime", &json!(true)),
        crate::active_skills::skill_data("castTimeOverride", &json!(0.4)),
    ]);
    let out = crate::common::eval_simple(&json!([skill]), &gem_slot("BloodWaveTest", false), "")?;
    assert!((num(&out, "Speed")? - 2.5).abs() < 1e-6);
    Ok(())
}
