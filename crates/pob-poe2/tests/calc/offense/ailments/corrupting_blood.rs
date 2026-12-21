//! Corrupted Blood output, scaling by Monster Power, and Corrupting Cry gem level inheritance.

use crate::common::builders::num;
use crate::common::{calculate_request, gem_slot, map_entry, skill_with_stat_map};
use crate::skills::skill_base_mods::base_mod;
use pob_core::{CalcPurpose, CalcRequest};
use serde_json::{Value, json};

#[test]
fn corrupted_blood_scales_with_modifiers_and_monster_power() -> Result<(), String> {
    let mut multiply = base_mod("CorruptedBloodMultiplyByMonsterPower", "FLAG", 1.0);
    multiply["value"] = json!(true);
    let mut skill = skill_with_stat_map(
        "CorruptedCryTest",
        Some(0.8),
        &["Warcry"],
        &["warcry"],
        &json!([]),
        &json!({}),
    );
    skill["stat_sets"][0]["base_mods"] = json!([
        base_mod("CorruptedBlood", "BASE", 100.0),
        base_mod("CorruptedBlood", "INC", 50.0),
        base_mod("CorruptedBlood", "MORE", 20.0),
        multiply,
    ]);
    let data = json!({ "skills": [skill] });
    let request = CalcRequest {
        purpose: CalcPurpose::Calcs,
        ..CalcRequest::default()
    };
    let default_out =
        calculate_request(&data, &gem_slot("CorruptedCryTest", false), "", &request)?.output;
    // Default monster power is 20: 100 * 1.5 * 1.2 * 20 = 3600.
    assert!((num(&default_out, "CorruptedBlood")? - 3600.0).abs() < 1e-6);
    assert_eq!(default_out.number("CorruptingBloodDPS"), None);
    let lines = default_out
        .breakdowns
        .as_ref()
        .and_then(|b| b.get("CorruptedBlood"))
        .map(|b| b.lines.clone());
    assert_eq!(
        lines,
        Some(vec![
            "100.00 ^8(base)".to_owned(),
            "x 1.50 ^8(increased/reduced corrupted blood)".to_owned(),
            "x 1.20 ^8(more/less corrupted blood)".to_owned(),
            "x 20 ^8(multiplied by monster power)".to_owned(),
            "= 3,600.00".to_owned(),
        ])
    );

    let custom = r#"<Input name="monsterPower" number="10"/>"#;
    let custom_out = calculate_request(
        &data,
        &gem_slot("CorruptedCryTest", false),
        custom,
        &request,
    )?
    .output;
    assert!((num(&custom_out, "CorruptedBlood")? - 1800.0).abs() < 1e-6);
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
        &json!([{ "key": "skill_corrupted_blood_amount_to_apply", "value": 1458.0 }]),
        &json!({
            "skill_corrupted_blood_amount_to_apply": map_entry(
                "SkillData", "LIST", Some("CorruptedBloodAmount"), 0
            )
        }),
    );
    triggered["stat_sets"][0]["base_mods"] =
        json!([crate::active_skills::skill_data("debuff", &json!(true))]);
    Ok(json!([warcry, support, triggered]))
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
fn corrupting_cry_amount_does_not_produce_stacked_dps() -> Result<(), String> {
    let stale_config = r#"<Input name="conditionCorruptingCryStages" number="7"/>"#;
    for config in ["", stale_config] {
        let out = corrupting_cry(1, 2, config, &CalcRequest::default())?;
        assert_eq!(out.number("CorruptingBloodDPS"), None);
        assert_eq!(num(&out, "FullDotDPS")?, 0.0);
    }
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
