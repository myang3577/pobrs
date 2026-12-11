//! Minions that the active skills of a build summon: Full DPS, output stats, and selection.

use crate::common::builders::num;
use crate::common::{eval_build_with_data, eval_build_with_raised_minions, skill_def};
use serde_json::{Value, json};

fn minion(name: &str, damage: f64, skills: &[&str]) -> Value {
    json!({
        "fire_resist": 20, "cold_resist": 0, "lightning_resist": 0, "chaos_resist": 0,
        "companion": { "fire_resist": 50, "cold_resist": 0, "lightning_resist": 0,
                       "chaos_resist": 0, "reservation": 30 },
        "spectre_reservation": 45, "limit": "ActiveSpectreLimit",
        "hostile": false, "name": name, "life": 2.0, "damage": damage, "damage_spread": 0.0,
        "attack_time": 1.0, "base_damage_ignores_attack_speed": true, "crit_chance": 5.0,
        "skill_list": skills
    })
}

/// A skill that summons one of two minions, and a skill that raises spectres.
fn minion_data() -> Value {
    let attack = |id: &str| skill_def(id, Some(1.0), &["Attack"], &["attack", "hit"], &json!([]));
    let mut summon = skill_def(
        "SummonTest",
        Some(1.0),
        &["Minion"],
        &["minion"],
        &json!([]),
    );
    summon["minion_list"] = json!(["Weak", "Strong"]);
    let mut slam = attack("Slam");
    slam["levels"][0]["base_multiplier"] = json!(3.0);
    let mut spectre = skill_def(
        "SpectreTest",
        Some(1.0),
        &["Minion", "HasReservation"],
        &["minion", "spectre"],
        &json!([]),
    );
    spectre["name"] = json!("Spectre: {0} ");
    let mut beast = skill_def(
        "BeastTest",
        Some(1.0),
        &["Minion", "HasReservation"],
        &["minion"],
        &json!([]),
    );
    beast["name"] = json!("Companion: {0}");
    json!({
        "skills": [summon, spectre, beast, attack("Bite"), slam],
        "minions": {
            "Weak": minion("Weak", 1.0, &["Bite", "Slam"]),
            "Strong": minion("Strong", 2.0, &["Bite"]),
        }
    })
}

fn build(gem: &str) -> Result<pob_poe2::calc::CalcOutput, String> {
    let group = format!(
        r#"<Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true">{gem}</Skill>"#
    );
    eval_build_with_data(&minion_data(), "", &group, "")
}

fn summon(attributes: &str) -> Result<pob_poe2::calc::CalcOutput, String> {
    build(&format!(
        r#"<Gem nameSpec="SummonTest" skillId="SummonTest" level="1" enabled="true" {attributes}/>"#
    ))
}

#[test]
fn the_minion_of_the_main_skill_has_its_own_stats() -> Result<(), String> {
    let out = summon("")?;
    let dps = num(&out, "Minion.TotalDPS")?;
    assert!(dps > 0.0, "{dps}");
    assert_eq!(num(&out, "FullDPS")?, dps);
    assert_eq!(num(&out, "CombinedDPS")?, 0.0);
    // 100 life of the ally life table of the fixture, and a life multiplier of 2.
    assert_eq!(num(&out, "Minion.Life")?, 200.0);
    assert_eq!(num(&out, "Minion.FireResist")?, 20.0);
    assert_eq!(num(&out, "Minion.CritMultiplier")?, 2.0);
    assert_eq!(num(&out, "Minion.AccuracyHitChance")?, 100.0);
    assert_eq!(num(&out, "Minion.SummonedMinionsPerCast")?, 1.0);
    let rows: Vec<&str> = out
        .full_dps_skills
        .iter()
        .map(|row| row.skill_name.as_str())
        .collect();
    assert_eq!(rows, ["Weak: Bite", "SummonTest"]);
    Ok(())
}

#[test]
fn full_dps_counts_each_minion() -> Result<(), String> {
    let one = num(&summon("")?, "FullDPS")?;
    let three = num(&summon(r#"count="3""#)?, "FullDPS")?;
    assert!((three - one * 3.0).abs() < 1e-9, "{three} {one}");
    Ok(())
}

#[test]
fn the_gem_selects_the_minion_and_its_skill() -> Result<(), String> {
    let hit = |attributes: &str| num(&summon(attributes)?, "Minion.PhysicalMinBase");
    assert_eq!(hit("")?, 10.0);
    assert_eq!(hit(r#"skillMinion="Strong""#)?, 20.0);
    assert_eq!(hit(r#"skillMinionSkill="2""#)?, 30.0);
    // An unknown minion and a skill number that is too high select the first and the last one.
    assert_eq!(hit(r#"skillMinion="Unknown""#)?, 10.0);
    assert_eq!(hit(r#"skillMinionSkill="9""#)?, 30.0);
    // The choice of the Calcs tab does not change the main output.
    assert_eq!(
        hit(r#"skillMinionCalcs="Strong" skillMinionSkillCalcs="2""#)?,
        10.0
    );
    Ok(())
}

/// A build with a skill that raises the minions of the build.
fn raise(skill: &str, raised: &str) -> Result<pob_poe2::calc::CalcOutput, String> {
    let group = format!(
        r#"<Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true">
            <Gem nameSpec="{skill}" skillId="{skill}" level="1" enabled="true" skillMinion="Strong"/></Skill>"#
    );
    eval_build_with_raised_minions(&minion_data(), raised, "", &group, "")
}

#[test]
fn spectres_and_beasts_of_the_build_fight_with_monster_damage() -> Result<(), String> {
    let spectre = raise(
        "SpectreTest",
        r#"<Spectre id="Weak"/><Spectre id="Strong"/>"#,
    )?;
    let beast = raise("BeastTest", r#"<BeastCompanion id="Strong"/>"#)?;
    // Monster damage 100 of the fixture x 2 (the minion) x 0.13: round(10 / 100 x 1.25, 2).
    let hit = num(&spectre, "Minion.PhysicalMinBase")?;
    assert_eq!(hit, 200.0);
    assert_eq!(num(&beast, "Minion.PhysicalMinBase")?, 200.0);
    assert_eq!(num(&spectre, "Minion.FireResist")?, 20.0);
    assert_eq!(num(&beast, "Minion.FireResist")?, 50.0);
    assert_eq!(num(&spectre, "ActiveMinionLimit")?, 0.0);
    // No spectre of the build: the skill summons nothing.
    let none = raise("SpectreTest", "")?;
    assert!(none.number("Minion.Life").is_none());
    assert_eq!(num(&none, "FullDPS")?, 0.0);
    Ok(())
}

#[test]
fn spectres_and_beasts_reserve_the_spirit_of_their_monster() -> Result<(), String> {
    let spectre = raise("SpectreTest", r#"<Spectre id="Strong"/>"#)?;
    assert_eq!(spectre.group_spirit_reservations[0].flat, 45.0);
    let beast = raise("BeastTest", r#"<BeastCompanion id="Strong"/>"#)?;
    assert_eq!(beast.group_spirit_reservations[0].percent, 30.0);
    Ok(())
}
