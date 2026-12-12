//! The rows of minion skills in Full DPS and the line under each row (`skillPart`,
//! `Calcs.lua:187,218,262`).

use pob_poe1::calc::Poe1CalcOutput;
use serde_json::json;

use super::fixtures::{SUMMON_GROUP, World, ZERO_ENEMY_MITIGATION, gem, group};
use crate::calc::fixtures::START_NODE;
use crate::{Spec, TestResult};

/// The name, the count, and the line under the row of each part of Full DPS.
fn rows(out: &Poe1CalcOutput) -> Vec<(&str, f64, Option<&str>)> {
    out.full_dps_parts
        .iter()
        .map(|part| (part.name.as_str(), part.count, part.skill_part.as_deref()))
        .collect()
}

#[test]
fn the_minion_row_names_the_minion_and_its_skill() -> TestResult {
    let out = World::new()?.run(SUMMON_GROUP)?;
    assert_eq!(
        rows(&out),
        [("SummonTestMinion", 1.0, Some("Test Minion: MinionStrike"))]
    );
    Ok(())
}

/// A skill that hits and also summons the minion, as Absolution does.
fn absolution() -> Result<World, Box<dyn std::error::Error>> {
    let mut world = World::new()?;
    world.skill(
        "Absolution",
        json!({"skill_types": ["Attack", "Melee", "Minion", "CreatesMinion"],
            "minion_list": ["TestMinion"]}),
    );
    Ok(world)
}

/// Calculates the skill groups `groups` with the configuration `config`.
fn run(
    world: &World,
    groups: &str,
    config: &[&str],
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let spec = Spec {
        config,
        groups,
        ..Spec::default()
    };
    world.run_edited(&spec, &[START_NODE], |_| {})
}

const COUNTED_ONCE: &str = r#"<Input name="absolutionSkillDamageCountedOnce" boolean="true"/>"#;

/// The player row shows `infoMessage2` when the minion deals damage, else the minion skill
/// (`minionName and activeSkill.infoMessage2 or activeSkill.skillPartName`).
#[test]
fn skill_damage_counted_once_shows_under_the_player_row() -> TestResult {
    let world = absolution()?;
    let groups = group("Absolution", "", "").replace("count=\"1\"", "count=\"2\"");
    let run = |config: &[&str]| run(&world, &groups, config);
    let minion = ("Absolution", 2.0, Some("Test Minion: MinionStrike"));
    let out = run(&ZERO_ENEMY_MITIGATION)?;
    assert_eq!(
        rows(&out),
        [minion, ("Absolution", 2.0, Some("MinionStrike"))]
    );
    let out = run(&[
        ZERO_ENEMY_MITIGATION[0],
        ZERO_ENEMY_MITIGATION[1],
        COUNTED_ONCE,
    ])?;
    assert_eq!(
        rows(&out),
        [minion, ("Absolution", 1.0, Some("Skill Damage"))]
    );
    Ok(())
}

/// A trigger without a recent kill leaves the skill self-cast, and upstream says so under the
/// player row (`CalcTriggers.lua:1186-1192`). "Skill Damage" replaces the message.
#[test]
fn a_self_cast_minion_skill_says_so_under_the_player_row() -> TestResult {
    let mut world = absolution()?;
    world.skill(
        "CastOnMeleeKill",
        json!({"name": "Cast on Melee Kill", "is_support": true, "skill_types": [],
            "add_skill_types": ["Triggered"]}),
    );
    let groups = group("Absolution", "", &gem("CastOnMeleeKill", ""));
    let run = |config: &[&str]| run(&world, &groups, config);
    let minion = ("Absolution", 1.0, Some("Test Minion: MinionStrike"));
    let self_cast = ("Absolution", 1.0, Some("DPS reported assuming Self-Cast"));
    assert_eq!(rows(&run(&ZERO_ENEMY_MITIGATION)?), [minion, self_cast]);
    let config = [
        ZERO_ENEMY_MITIGATION[0],
        ZERO_ENEMY_MITIGATION[1],
        COUNTED_ONCE,
    ];
    assert_eq!(
        rows(&run(&config)?),
        [minion, ("Absolution", 1.0, Some("Skill Damage"))]
    );
    Ok(())
}
