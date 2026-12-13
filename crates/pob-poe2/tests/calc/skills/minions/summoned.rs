//! Minions that the active skills of a build summon: Full DPS, output stats, and selection.

use crate::common::builders::num;
use crate::common::{
    eval_build_with_data, eval_build_with_raised_minions, fire_spell, map_entry, skill_def,
    skill_with_stat_map,
};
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
pub(crate) fn minion_data() -> Value {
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
    assert_eq!(rows, ["Weak: Bite"]);
    Ok(())
}

#[test]
fn the_full_dps_row_of_the_minion_names_the_minion_and_its_skill() -> Result<(), String> {
    // `Calcs.lua:373`: `skillPart` is the minion name and its skill.
    let out = summon("")?;
    let rows: Vec<_> = out
        .full_dps_parts
        .iter()
        .map(|part| (part.name.as_str(), part.skill_part.as_deref()))
        .collect();
    assert_eq!(rows, [("SummonTest", Some("Weak: Bite"))]);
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
    let hit = |attributes: &str| num(&summon(attributes)?, "Minion.MainHand.PhysicalMinBase");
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

#[test]
fn an_attacking_minion_reports_its_average_hit_on_the_hand() -> Result<(), String> {
    let out = summon("")?;
    assert_eq!(out.number("Minion.AverageHit"), None);
    assert!(num(&out, "Minion.MainHand.AverageHit")? > 0.0);
    Ok(())
}

#[test]
fn the_seals_of_a_support_do_not_increase_the_damage_of_a_minion() -> Result<(), String> {
    // Upstream gives the bonuses of seals to the main skill of the player (`CalcOffence.lua:1454`).
    let mut seals = skill_with_stat_map(
        "SealSupport",
        None,
        &[],
        &[],
        &json!([
            { "key": "sealed", "value": 1.0 }, { "key": "damage_seal", "value": 1.0 },
            { "key": "seals", "value": 5.0 }, { "key": "seal_time", "value": 50.0 }
        ]),
        &json!({
            "sealed": map_entry("HasSeals", "FLAG", None, 0),
            "damage_seal": map_entry("DamageSeal", "FLAG", None, 0),
            "seals": map_entry("SealCount", "BASE", None, 0),
            "seal_time": map_entry("SealGainFrequency", "BASE", None, 0),
        }),
    );
    seals["is_support"] = json!(true);
    let mut data = minion_data();
    if let Some(skills) = data["skills"].as_array_mut() {
        skills.push(fire_spell("Spell", 100.0, 100.0));
        skills.push(seals);
    }
    let dps_multiplier = |skill: &str, key: &str| -> Result<f64, String> {
        let group = format!(
            r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="{skill}" skillId="{skill}" level="1" enabled="true"/>
            <Gem nameSpec="SealSupport" skillId="SealSupport" level="1" enabled="true"/></Skill>"#
        );
        num(&eval_build_with_data(&data, "", &group, "")?, key)
    };
    assert!(dps_multiplier("Spell", "DpsMultiplier")? > 1.0);
    assert_eq!(dps_multiplier("SummonTest", "Minion.DpsMultiplier")?, 1.0);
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
    let hit = num(&spectre, "Minion.MainHand.PhysicalMinBase")?;
    assert_eq!(hit, 200.0);
    assert_eq!(num(&beast, "Minion.MainHand.PhysicalMinBase")?, 200.0);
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

#[test]
fn absolution_can_count_its_hits_once() -> Result<(), String> {
    // A spell that hits and summons a minion, as Absolution does.
    let mut data = minion_data();
    let mut absolution = fire_spell("Absolution", 10.0, 10.0);
    absolution["skill_types"] = json!(["Spell", "Damage", "Fire", "Minion"]);
    absolution["minion_list"] = json!(["Weak"]);
    data["skills"]
        .as_array_mut()
        .ok_or("no skills")?
        .push(absolution);
    let group = r#"<Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true">
        <Gem nameSpec="Absolution" skillId="Absolution" level="1" enabled="true" count="2"/></Skill>"#;
    let rows = |config: &str| {
        let out = eval_build_with_data(&data, "", group, config)?;
        let rows: Vec<(String, f64, Option<String>)> = out
            .full_dps_parts
            .iter()
            .filter(|part| part.name == "Absolution")
            .map(|part| (part.name.clone(), part.count, part.skill_part.clone()))
            .collect();
        Ok::<_, String>(rows)
    };
    let row = |count: f64, part: &str| ("Absolution".to_owned(), count, Some(part.to_owned()));
    // Upstream: `minionContributed and infoMessage2 or skillPartName` (`Calcs.lua:391`).
    assert_eq!(rows("")?, [row(2.0, "Weak: Bite"), row(2.0, "Bite")]);
    let once = r#"<Input name="absolutionSkillDamageCountedOnce" boolean="true"/>"#;
    assert_eq!(
        rows(once)?,
        [row(2.0, "Weak: Bite"), row(1.0, "Skill Damage")]
    );
    Ok(())
}

#[test]
fn spectre_and_companion_full_dps_and_bleed_source_name_the_minion() -> Result<(), String> {
    // Upstream `calcs.getActiveSkillDisplayName`
    // (`CalcActiveSkill.lua:265-276`, `Calcs.lua:361-376`).
    let mut data = minion_data();
    data["skills"][3]["stat_sets"][0]["base_mods"] = json!([{
        "name": "BleedChance",
        "mod_type": "BASE",
        "value": 100.0,
        "flags": 0,
        "keyword_flags": 0,
        "tags": []
    }]);
    let group = |skill: &str| {
        format!(
            r#"<Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true">
                <Gem nameSpec="{skill}" skillId="{skill}" level="1" enabled="true" skillMinion="Strong"/></Skill>"#
        )
    };
    let spectre = eval_build_with_raised_minions(
        &data,
        r#"<Spectre id="Strong"/>"#,
        "",
        &group("SpectreTest"),
        "",
    )?;
    let parts: Vec<_> = spectre
        .full_dps_parts
        .iter()
        .map(|part| {
            (
                part.name.as_str(),
                part.skill_part.as_deref(),
                part.source.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        parts,
        [
            ("Spectre: Strong", Some("Strong: Bite"), None),
            ("Best Bleed DPS", None, Some("Spectre: Strong")),
        ]
    );
    let beast = eval_build_with_raised_minions(
        &data,
        r#"<BeastCompanion id="Strong"/>"#,
        "",
        &group("BeastTest"),
        "",
    )?;
    let beast_parts: Vec<_> = beast
        .full_dps_parts
        .iter()
        .map(|part| (part.name.as_str(), part.source.as_deref()))
        .collect();
    assert_eq!(
        beast_parts,
        [
            ("Companion: Strong", None),
            ("Best Bleed DPS", Some("Companion: Strong")),
        ]
    );
    Ok(())
}
