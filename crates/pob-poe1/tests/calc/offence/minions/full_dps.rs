//! The rows of minion skills in Full DPS and the line under each row (`skillPart`,
//! `Calcs.lua:187,218,262`).

use serde_json::json;

use super::fixtures::{SUMMON_GROUP, World, ZERO_ENEMY_MITIGATION, group};
use crate::calc::fixtures::START_NODE;
use crate::{Spec, TestResult};

/// The name, the count, and the line under the row of each part of Full DPS.
fn rows(out: &pob_poe1::calc::Poe1CalcOutput) -> Vec<(&str, f64, Option<&str>)> {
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

#[test]
fn skill_damage_counted_once_shows_under_the_player_row() -> TestResult {
    // An attack that also summons the minion, as Absolution does.
    let mut world = World::new()?;
    world.skill(
        "Absolution",
        json!({"skill_types": ["Attack", "Melee", "Minion", "CreatesMinion"],
            "minion_list": ["TestMinion"]}),
    );
    let groups = group("Absolution", "", "").replace("count=\"1\"", "count=\"2\"");
    let counted_once = r#"<Input name="absolutionSkillDamageCountedOnce" boolean="true"/>"#;
    let run = |config: &[&str]| {
        let spec = Spec {
            groups: &groups,
            config,
            ..Spec::default()
        };
        world.run_edited(&spec, &[START_NODE], |_| {})
    };
    let minion = ("Absolution", 2.0, Some("Test Minion: MinionStrike"));
    let out = run(&ZERO_ENEMY_MITIGATION)?;
    // Upstream: `minionName and infoMessage2 or skillPartName` (`Calcs.lua:262`).
    assert_eq!(
        rows(&out),
        [minion, ("Absolution", 2.0, Some("MinionStrike"))]
    );
    let out = run(&[
        ZERO_ENEMY_MITIGATION[0],
        ZERO_ENEMY_MITIGATION[1],
        counted_once,
    ])?;
    assert_eq!(
        rows(&out),
        [minion, ("Absolution", 1.0, Some("Skill Damage"))]
    );
    Ok(())
}
