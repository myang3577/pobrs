//! The skills of Full DPS, each calculated as the main skill.

use serde_json::json;

use crate::common::builders::num;
use crate::common::{eval_build, fire_spell, skill_def};

/// A group with the skill `id` that counts in Full DPS.
fn group(id: &str) -> String {
    format!(
        r#"<Skill enabled="true" includeInFullDPS="true"><Gem nameSpec="{id}" skillId="{id}" level="1" enabled="true"/></Skill>"#
    )
}

#[test]
fn a_full_dps_skill_has_no_conditions_of_the_main_skill() -> Result<(), String> {
    let attack = skill_def(
        "Hitter",
        Some(1.0),
        &["Attack"],
        &["attack", "hit"],
        &json!([]),
    );
    let skills = json!([attack, fire_spell("Bolt", 100.0, 100.0)]);
    let config =
        r#"<Input name="customMods" string="100% increased Damage if you've Attacked Recently"/>"#;
    // The first group is the main group.
    let calculate = |groups: [&str; 2]| {
        let block = groups.map(group).concat();
        eval_build(&skills, &json!([]), "", &block, config)
    };
    let attack_main = calculate(["Hitter", "Bolt"])?;
    let spell_main = calculate(["Bolt", "Hitter"])?;
    // Upstream calculates Bolt with Bolt as the main skill, which has not attacked
    // (`Calcs.lua:356-357`).
    let bolt = |out: &pob_poe2::calc::CalcOutput| {
        out.full_dps_skills
            .iter()
            .find(|row| row.skill_name == "Bolt")
            .map(|row| row.hit_dps)
    };
    assert_eq!(bolt(&attack_main), Some(num(&spell_main, "TotalDPS")?));
    assert_eq!(bolt(&spell_main), Some(num(&spell_main, "TotalDPS")?));
    Ok(())
}

#[test]
fn full_dps_includes_the_selected_group_when_it_is_disabled() -> Result<(), String> {
    let skills = json!([fire_spell("Bolt", 100.0, 100.0)]);
    let disabled = group("Bolt").replacen(r#"enabled="true""#, r#"enabled="false""#, 1);
    let eval = |skills_xml: &str| eval_build(&skills, &json!([]), "", skills_xml, "");
    let counted = eval(&disabled)?;
    assert!(num(&counted, "TotalDPS")? > 0.0);
    assert_eq!(
        counted.number("FullDPS"),
        eval(&group("Bolt"))?.number("FullDPS")
    );
    let excluded = disabled.replace(r#"includeInFullDPS="true""#, r#"includeInFullDPS="false""#);
    assert_eq!(eval(&excluded)?.number("FullDPS"), Some(0.0));
    Ok(())
}

#[test]
fn fractional_gem_and_group_counts_scale_full_dps() -> Result<(), String> {
    let skills = json!([fire_spell("Bolt", 100.0, 100.0)]);
    // The count and the hit DPS of the Full DPS row of Bolt.
    let row = |skills_xml: &str| {
        let out = eval_build(&skills, &json!([]), "", skills_xml, "")?;
        let row = out.full_dps_skills.first().ok_or("no Full DPS row")?;
        Ok::<_, String>((row.count, row.hit_dps / num(&out, "TotalDPS")?))
    };
    // Upstream `calcs.getActiveSkillCount` uses the count without a lower limit.
    let gem_count = group("Bolt").replace(r#"level="1""#, r#"level="1" count="0.5""#);
    assert_eq!(row(&gem_count)?, (0.5, 0.5));
    let group_count = gem_count.replace(
        r#"includeInFullDPS="true""#,
        r#"includeInFullDPS="true" groupCount="2.5""#,
    );
    assert_eq!(row(&group_count)?, (2.5, 2.5));
    Ok(())
}
