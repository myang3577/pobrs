//! The innate modifiers of a minion type.

use super::summoned::minion_data;
use crate::common::builders::num;
use crate::common::eval_build_with_data;
use serde_json::json;

#[test]
fn an_innate_attack_speed_final_of_the_minion_speeds_up_its_attacks() -> Result<(), String> {
    let speed = |mod_list: serde_json::Value| -> Result<f64, String> {
        let mut data = minion_data();
        data["minions"]["Weak"]["mod_list"] = mod_list;
        let group = r#"<Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true"><Gem nameSpec="SummonTest" skillId="SummonTest" level="1" enabled="true"/></Skill>"#;
        num(&eval_build_with_data(&data, "", group, "")?, "Minion.Speed")
    };
    // The innate mod of Raging Spirits (`active_skill_attack_speed_+%_final`).
    let raging = json!([{
        "name": "SkillData", "mod_type": "LIST", "flags": 0, "keyword_flags": 0, "tags": [],
        "value": { "key": "attackSpeedFinal", "value": 40 }
    }]);
    assert!((speed(raging)? / speed(json!([]))? - 1.4).abs() < 1e-9);
    Ok(())
}
