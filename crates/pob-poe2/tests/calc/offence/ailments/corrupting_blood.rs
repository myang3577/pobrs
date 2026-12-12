//! Damage and Full DPS from different sources of Corrupting Blood.

use crate::common::builders::num;
use crate::common::{calculate_request, eval_simple, gem_slot, map_entry, skill_with_stat_map};
use crate::skills::skill_base_mods::base_mod;
use pob_core::{CalcMode, CalcPurpose, CalcRequest};
use serde_json::{Value, json};

#[test]
fn bloodbarrier_scales_with_life_and_full_dps_counts_only_the_stronger_source() -> Result<(), String>
{
    let mut bloodbarrier = skill_with_stat_map(
        "BloodbarrierPlayer",
        Some(0.0),
        &["Duration", "DamageOverTime"],
        &[],
        &json!([]),
        &json!({}),
    );
    let mut blood_flag = base_mod("dotIsCorruptingBlood", "FLAG", 1.0);
    blood_flag["value"] = json!(true);
    bloodbarrier["stat_sets"][0]["base_mods"] = json!([blood_flag]);

    let mut stronger = skill_with_stat_map(
        "CorruptedCryTest",
        Some(0.0),
        &["DamageOverTime"],
        &[],
        &json!([{ "key": "base_dot", "value": 1000.0 }]),
        &json!({ "base_dot": map_entry("SkillData", "LIST", Some("PhysicalDot"), 0) }),
    );
    stronger["stat_sets"][0]["base_mods"] = json!([blood_flag]);

    let slots: String = ["BloodbarrierPlayer", "CorruptedCryTest"]
        .map(|id| gem_slot(id, false).replace("<Skill ", "<Skill includeInFullDPS=\"true\" "))
        .concat();
    let config = r#"<Input name="customMods" string="Inflict Corrupted Blood for 5.55 seconds on Block, dealing 55.5% of your maximum Life as Physical damage per second"/>"#;
    let out = eval_simple(&json!([bloodbarrier, stronger]), &slots, config)?;
    let life_damage = (num(&out, "Life")? * 0.555).ceil();
    assert_eq!(num(&out, "CorruptingBloodDPS")?, life_damage);
    assert_eq!(num(&out, "CombinedDPS")?, life_damage);
    assert_eq!(num(&out, "TotalDot")?, 0.0);
    assert_eq!(num(&out, "FullDotDPS")?, 1000.0);
    assert_eq!(num(&out, "FullDPS")?, 1000.0);
    let [weaker, stronger] = out.full_dps_skills.as_slice() else {
        return Err("expected a row for each skill group".to_owned());
    };
    assert_eq!(weaker.group_index, 0);
    assert_eq!(weaker.skill_name, "BloodbarrierPlayer");
    assert_eq!(weaker.share_percent, 0.0);
    assert_eq!(weaker.dot_dps, 0.0);
    assert_eq!(stronger.group_index, 1);
    assert_eq!(stronger.group_label, "CorruptedCryTest");
    assert_eq!(stronger.count, 1.0);
    assert_eq!(stronger.dot_dps, 1000.0);
    assert_eq!(stronger.combined_dps, 1000.0);
    assert_eq!(stronger.share_percent, 100.0);
    Ok(())
}

fn corrupting_cry_skills() -> Result<Value, String> {
    let mut warcry = skill_with_stat_map(
        "TestCry",
        Some(0.8),
        &["Warcry"],
        &["warcry"],
        &json!([]),
        &json!({}),
    );
    // Levels 1 to 5, which Corrupted Cry inherits.
    let (level, set_level) = (
        warcry["levels"][0].clone(),
        warcry["stat_sets"][0]["levels"][0].clone(),
    );
    for number in 2..=5 {
        let mut next = level.clone();
        next["level"] = json!(number);
        warcry["levels"].as_array_mut().ok_or("levels")?.push(next);
        let mut next = set_level.clone();
        next["level"] = json!(number);
        warcry["stat_sets"][0]["levels"]
            .as_array_mut()
            .ok_or("stat set levels")?
            .push(next);
    }
    let mut support = skill_with_stat_map(
        "SupportCorruptingCryTest",
        None,
        &[],
        &[],
        &json!([]),
        &json!({}),
    );
    support["is_support"] = json!(true);
    support["require_skill_types"] = json!(["Warcry"]);
    let mut triggered = skill_with_stat_map(
        "TriggeredCorruptingCryTest",
        Some(1.0),
        &[
            "SkillGrantedBySupport",
            "Triggered",
            "DamageOverTime",
            "Physical",
        ],
        &[],
        &json!([{ "key": "base_dot", "value": 100.0 }]),
        &json!({ "base_dot": map_entry("SkillData", "LIST", Some("PhysicalDot"), 0) }),
    );
    let mut blood_flag = base_mod("dotIsCorruptingBlood", "FLAG", 1.0);
    blood_flag["value"] = json!(true);
    let mut warcry_damage = base_mod("WarcryDamageAppliesToSkill", "FLAG", 1.0);
    warcry_damage["value"] = json!(true);
    let mut stage_more = base_mod("Damage", "MORE", 100.0);
    stage_more["tags"] =
        json!([{ "type": "Multiplier", "var": "CorruptingCryStageAfterFirst", "limit": 9.0 }]);
    triggered["stat_sets"][0]["base_mods"] = json!([blood_flag, warcry_damage, stage_more]);
    Ok(json!([warcry, support, triggered]))
}

fn corrupting_cry_full_dot(config: &str) -> Result<f64, String> {
    corrupting_cry_full_dot_in(CalcMode::Effective, config)
}

/// Full DPS of damage over time of a warcry with Corrupting Cry, in the calculation mode `mode`.
fn corrupting_cry_full_dot_in(mode: CalcMode, config: &str) -> Result<f64, String> {
    let request = CalcRequest {
        mode,
        ..CalcRequest::default()
    };
    let out = corrupting_cry(1, 1, config, &request)?;
    num(&out, "FullDotDPS")
}

/// A warcry of level `level` with Corrupting Cry. The main skill is the active skill `main` of
/// the group: 1 for the warcry, 2 for Corrupted Cry.
fn corrupting_cry(
    level: u32,
    main: u32,
    config: &str,
    request: &CalcRequest<'_>,
) -> Result<pob_poe2::calc::CalcOutput, String> {
    let gems = json!([{
        "id": "G/SupportCorruptingCryTest", "name": "SupportCorruptingCryTest",
        "granted_effect_id": "SupportCorruptingCryTest", "is_support": true,
        "natural_max_level": 1, "req_str": 100, "req_dex": 0, "req_int": 0,
        "additional_granted_effect_ids": ["TriggeredCorruptingCryTest"],
        "secondary_granted_effect_id": null, "tags": []
    }]);
    let slots = format!(
        r#"<Skill mainActiveSkill="{main}" enabled="true" includeInFullDPS="true">
        <Gem nameSpec="TestCry" skillId="TestCry" level="{level}" enabled="true"/>
        <Gem nameSpec="SupportCorruptingCryTest" skillId="SupportCorruptingCryTest" level="1" enabled="true"/>
        </Skill>"#
    );
    let data = json!({ "gems": gems, "skills": corrupting_cry_skills()? });
    Ok(calculate_request(&data, &slots, config, request)?.output)
}

#[test]
fn corrupting_cry_support_adds_corrupted_blood_with_warcry_damage_and_stages_to_full_dps()
-> Result<(), String> {
    let warcry_damage = r#"<Input name="customMods" string="50% increased Damage with Warcries"/>"#;
    // Ten stages by default: 100 base, 900% more from nine stages after the first, 50% increased.
    assert_eq!(corrupting_cry_full_dot(warcry_damage)?, 1500.0);
    let one_stage =
        format!(r#"{warcry_damage}<Input name="conditionCorruptingCryStages" number="1"/>"#);
    assert_eq!(corrupting_cry_full_dot(&one_stage)?, 150.0);
    assert_eq!(corrupting_cry_full_dot("")?, 1000.0);
    Ok(())
}

#[test]
fn the_corrupted_blood_stages_of_the_config_need_the_effective_mode() -> Result<(), String> {
    // `ConfigOptions.lua:341` adds the stages with `Condition:Effective`. Upstream's Corrupted Cry
    // of a corpus build deals 3605 damage per second in the other modes, and 36052 with 10 stages.
    for mode in [CalcMode::Unbuffed, CalcMode::Buffed, CalcMode::Combat] {
        assert_eq!(corrupting_cry_full_dot_in(mode, "")?, 100.0, "{mode:?}");
    }
    assert_eq!(corrupting_cry_full_dot_in(CalcMode::Effective, "")?, 1000.0);
    Ok(())
}

#[test]
fn corrupted_cry_shows_the_level_of_the_warcry_as_its_own() -> Result<(), String> {
    let request = CalcRequest {
        purpose: CalcPurpose::Calcs,
        ..CalcRequest::default()
    };
    let out = corrupting_cry(5, 2, "", &request)?;
    assert_eq!(num(&out, "GemLevel")?, 5.0);
    // `CalcPerform.lua:3720-3744`: the skill inherits the level of the warcry as its `GemLevel`,
    // as upstream's Corrupted Cry of Seismic Cry of level 23 shows "23 ^8(level from gem)".
    let lines = out.breakdowns.as_ref().and_then(|b| b.get("GemLevel"));
    assert_eq!(
        lines.map(|b| b.lines.clone()),
        Some(vec!["5 ^8(level from gem)".to_owned(), "= 5".to_owned()])
    );
    Ok(())
}
