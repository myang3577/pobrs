//! The level of a minion that a skill granted by a support summons, when its socket group uses the
//! other weapon set.

use pob_poe2::calc::CalcOutput;
use serde_json::{Value, json};

use super::support_granted::minion_data;
use crate::common::builders::weapon_base;
use crate::common::eval_build_with_data;

/// Adds level 2 to a skill, with the values of level 1.
fn with_level_2(skill: &mut Value) {
    let mut level = skill["levels"][0].clone();
    level["level"] = json!(2);
    skill["levels"] = json!([skill["levels"][0], level]);
    for set in skill["stat_sets"].as_array_mut().into_iter().flatten() {
        if let Some(first) = set["levels"].get(0).cloned() {
            let mut second = first.clone();
            second["level"] = json!(2);
            set["levels"] = json!([first, second]);
        }
    }
}

/// A wand in weapon set 2 gives `+1 to Level of all Spell Skills`.
const WAND_IN_SET_2: &str = r#"<Items activeItemSet="1"><Item id="1">Rarity: MAGIC
Test Wand
+1 to Level of all Spell Skills</Item>
<ItemSet id="1" useSecondWeaponSet="false"><Slot name="Weapon 1 Swap" itemId="1"/></ItemSet></Items>"#;

/// The calculation of a build with a group that uses weapon set 1 and one that uses weapon set 2.
/// The spell of the group of set 2 has a support that grants a minion at the level of the spell.
/// `set_2_first` makes that group the first one, which has the main skill.
fn calculate(set_2_first: bool) -> Result<CalcOutput, String> {
    let mut data = minion_data(0.0);
    let skills = data["skills"].as_array_mut().ok_or("expected skills")?;
    for skill in skills.iter_mut() {
        if skill["id"] == "CastTest" || skill["id"] == "TriggeredLivingTest" {
            with_level_2(skill);
        }
        if skill["id"] == "TriggeredLivingTest" {
            skill["stat_sets"][0]["base_mods"] = json!([{
                "name": "SkillData", "mod_type": "LIST", "flags": 0, "keyword_flags": 0, "tags": [],
                "value": { "key": "minionLevelIsTriggeredSkillLevel", "value": true }
            }]);
        }
    }
    skills.push(crate::common::fire_spell("OtherTest", 10.0, 10.0));
    data["gems"]
        .as_array_mut()
        .ok_or("expected gems")?
        .push(crate::common::active_gem("CastTest", &["spell"]));
    data["bases"] = json!([weapon_base("Test Wand", "Wand", 5.0, 5.0, 1.0, None)]);
    let set_1 = r#"<Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true" set1="true" set2="false"><Gem nameSpec="OtherTest" skillId="OtherTest" level="1" enabled="true"/></Skill>"#;
    let set_2 = r#"<Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true" set1="false" set2="true"><Gem nameSpec="CastTest" skillId="CastTest" level="1" enabled="true"/><Gem nameSpec="SupportLivingTest" skillId="SupportLivingTest" level="1" enabled="true"/></Skill>"#;
    let groups = if set_2_first {
        format!("{set_2}{set_1}")
    } else {
        format!("{set_1}{set_2}")
    };
    eval_build_with_data(&data, WAND_IN_SET_2, &groups, "")
}

fn minion_hit_dps(out: &CalcOutput) -> Result<f64, String> {
    out.full_dps_skills
        .iter()
        .find(|row| row.skill_name.contains("TestZap"))
        .map(|row| row.hit_dps)
        .ok_or_else(|| format!("no minion row in {:?}", out.full_dps_skills))
}

#[test]
fn minion_level_comes_from_the_weapon_set_of_the_main_skill() -> Result<(), String> {
    // Upstream: Fury of the Mountain is level 20 in weapon set 1 and 25 in weapon set 2. The
    // Living Lightning minion of its group, which uses set 2, is level 40 in Full DPS when the main
    // skill uses set 1 (863.28 DPS), and level 50 when the main skill uses set 2 (1,554.65 DPS).
    let from_set_1 = minion_hit_dps(&calculate(false)?)?;
    let from_set_2 = minion_hit_dps(&calculate(true)?)?;
    assert!(from_set_1 > 0.0);
    // The damage table of the fixtures gives a level 2 minion twice the damage of a level 1 one.
    assert!(
        (from_set_2 / from_set_1 - 2.0).abs() < 1e-9,
        "{from_set_1} {from_set_2}"
    );
    Ok(())
}
