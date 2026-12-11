//! Umbral Well replaces skeletal minions with Umbral Souls (`CalcPerform.lua:1431-1460`).

use crate::common::builders::num;
use crate::common::{eval_build_with_data, fire_spell, map_entry, skill_def, skill_with_stat_map};
use serde_json::json;

const UMBRAL_WELL: &str = "Skeletal Minions you would create instead grant you Umbral Souls for each Minion you would have created";

/// A spell, and three minions of the skill `summon` with an Umbral Soul of 15%.
fn eval(summon: &str, umbral_well: bool) -> Result<pob_poe2::calc::CalcOutput, String> {
    let mut soul = skill_with_stat_map(
        summon,
        Some(1.0),
        &["Minion"],
        &["minion"],
        &json!([{ "key": "soul", "value": 15.0 }]),
        &json!({ "soul": map_entry("UmbralWellBuffValue", "BASE", None, 0) }),
    );
    soul["minion_list"] = json!(["Skeleton"]);
    let bite = skill_def(
        "Bite",
        Some(1.0),
        &["Attack"],
        &["attack", "hit"],
        &json!([]),
    );
    let data = json!({
        "skills": [fire_spell("CastTest", 100.0, 100.0), soul, bite],
        "minions": { "Skeleton": {
            "fire_resist": 0, "cold_resist": 0, "lightning_resist": 0, "chaos_resist": 0,
            "companion": { "fire_resist": 0, "cold_resist": 0, "lightning_resist": 0,
                           "chaos_resist": 0, "reservation": 30 },
            "spectre_reservation": 45, "hostile": false, "name": "Skeleton", "life": 1.0,
            "damage": 1.0, "damage_spread": 0.0, "attack_time": 1.0, "crit_chance": 5.0,
            "base_damage_ignores_attack_speed": true, "limit": "ActiveSkeletonLimit",
            "skill_list": ["Bite"]
        } }
    });
    let groups = format!(
        r#"<Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true"><Gem nameSpec="CastTest" skillId="CastTest" level="1" enabled="true"/></Skill>
        <Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true"><Gem nameSpec="{summon}" skillId="{summon}" level="1" enabled="true" count="3"/></Skill>"#
    );
    let config = if umbral_well {
        format!(r#"<Input name="customMods" string="{UMBRAL_WELL}"/>"#)
    } else {
        String::new()
    };
    eval_build_with_data(&data, "", &groups, &config)
}

#[test]
fn skeletal_minions_deal_no_damage_and_give_the_player_a_soul_each() -> Result<(), String> {
    let summon = "SummonSkeletalStormMagesPlayer";
    let without = eval(summon, false)?;
    let spell = num(&without, "TotalDPS")?;
    assert!(num(&without, "FullDPS")? > num(&without, "CombinedDPS")?);

    let with = eval(summon, true)?;
    // 15% increased Spell damage for each of the three minions.
    let boosted = num(&with, "TotalDPS")?;
    assert!((boosted / spell - 1.45).abs() < 1e-9, "{boosted} {spell}");
    assert_eq!(num(&with, "FullDPS")?, num(&with, "CombinedDPS")?);
    Ok(())
}

#[test]
fn other_minions_than_skeletons_give_no_soul() -> Result<(), String> {
    let summon = "SummonTest";
    let spell = num(&eval(summon, false)?, "TotalDPS")?;
    assert_eq!(num(&eval(summon, true)?, "TotalDPS")?, spell);
    Ok(())
}
