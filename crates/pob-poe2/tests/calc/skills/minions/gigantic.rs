//! Gigantic minions: 20% more life and damage in the combat modes (`CalcPerform.lua:534-537`).

use super::summoned::minion_data;
use crate::common::builders::num;
use crate::common::{calculate_request, minion_entry, skill_with_stat_map};
use pob_core::{CalcMode, CalcRequest};
use serde_json::json;

fn minion_life(mode: CalcMode) -> Result<f64, String> {
    let mut data = minion_data();
    let mut summon = skill_with_stat_map(
        "SummonTest",
        Some(1.0),
        &["Minion"],
        &["minion"],
        &json!([{ "key": "minions_are_gigantic", "value": 1 }]),
        &json!({ "minions_are_gigantic": minion_entry("Gigantic", "FLAG") }),
    );
    summon["minion_list"] = json!(["Weak"]);
    data["skills"][0] = summon;
    let group = r#"<Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true"><Gem nameSpec="SummonTest" skillId="SummonTest" level="1" enabled="true"/></Skill>"#;
    let request = CalcRequest {
        mode,
        ..CalcRequest::default()
    };
    num(
        &calculate_request(&data, group, "", &request)?.output,
        "Minion.Life",
    )
}

#[test]
fn a_gigantic_minion_has_more_life_in_the_combat_modes_only() -> Result<(), String> {
    // Upstream's Kelari with Hulking Minions: 5308 x 2.27 = 12049 life when unbuffed and
    // buffed, and x 1.20 = 14459 in combat and effective. The fixture minion has 200 life.
    assert_eq!(minion_life(CalcMode::Unbuffed)?, 200.0);
    assert_eq!(minion_life(CalcMode::Buffed)?, 200.0);
    assert_eq!(minion_life(CalcMode::Combat)?, 240.0);
    assert_eq!(minion_life(CalcMode::Effective)?, 240.0);
    Ok(())
}
