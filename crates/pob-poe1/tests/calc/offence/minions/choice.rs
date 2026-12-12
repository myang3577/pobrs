//! The minion that a skill summons, the skill that it uses, and its level.

use serde_json::json;

use super::fixtures::{SUMMON_GROUP, World, ZERO_ENEMY_MITIGATION, gem, group, skill_data};
use crate::calc::fixtures::{START_NODE, assert_close};
use crate::{Spec, TestResult};

const SUMMON: &str = "SummonTestMinion";

/// A world whose skill summons `TestMinion` or `StrongMinion`, which deals double damage.
fn two_minions() -> Result<World, Box<dyn std::error::Error>> {
    let mut world = World::new()?;
    world.minion("StrongMinion", json!({"damage": 2.0}));
    world.skill(
        SUMMON,
        json!({"minion_list": ["TestMinion", "StrongMinion"]}),
    );
    Ok(world)
}

fn dps(world: &World, attrs: &str) -> Result<f64, Box<dyn std::error::Error>> {
    let out = world.run(&group(SUMMON, attrs, ""))?;
    assert_close(out.stat("FullDPS"), out.stat("Minion.TotalDPS"));
    Ok(out.stat("Minion.TotalDPS"))
}

#[test]
fn the_gem_selects_the_minion() -> TestResult {
    let world = two_minions()?;
    assert_close(dps(&world, "")?, 101.5);
    assert_close(dps(&world, "skillMinion=\"StrongMinion\"")?, 203.0);
    assert_close(dps(&world, "skillMinion=\"NoMinion\"")?, 101.5);
    Ok(())
}

#[test]
fn the_gem_selects_the_skill_of_the_minion() -> TestResult {
    let mut world = World::new()?;
    let mut level = json!({"stat_interpolation": [], "level": 1, "level_requirement": 1,
        "cost": {}, "reservation": {}, "vaal_stored_uses": null,
        "soul_prevention_duration": null, "pvp_damage_multiplier": null});
    level["base_multiplier"] = json!(3.0);
    world.skill("MinionSlam", json!({"levels": [level]}));
    world.minion(
        "TestMinion",
        json!({"skill_list": ["MinionStrike", "MinionSlam"]}),
    );
    assert_close(dps(&world, "")?, 101.5);
    assert_close(dps(&world, "skillMinionSkill=\"1\"")?, 101.5);
    assert_close(dps(&world, "skillMinionSkill=\"2\"")?, 304.5);
    // A number after the last skill selects the last skill.
    assert_close(dps(&world, "skillMinionSkill=\"9\"")?, 304.5);
    Ok(())
}

#[test]
fn a_support_adds_a_minion_to_the_skill() -> TestResult {
    let mut world = World::new()?;
    world.minion("StrongMinion", json!({"damage": 2.0}));
    world.skill(
        "AddMinion",
        json!({"is_support": true, "skill_types": [], "add_minion_list": ["StrongMinion"]}),
    );
    let support = gem("AddMinion", "");
    let run = |attrs: &str| world.run(&group(SUMMON, attrs, &support));
    assert_close(run("")?.stat("Minion.TotalDPS"), 101.5);
    let strong = run("skillMinion=\"StrongMinion\"")?;
    assert_close(strong.stat("Minion.TotalDPS"), 203.0);
    Ok(())
}

#[test]
fn the_skill_data_sets_the_level_of_the_minion() -> TestResult {
    let mut world = World::new()?;
    let damage: Vec<f64> = (1..=100).map(|level| f64::from(level) * 10.0).collect();
    world.constants.monster_tables.ally_damage = damage.try_into()?;
    // Each case: the data of the skill, and the level of the minion of a player of level 30.
    for (data, level) in [
        (json!([]), 1.0),
        (json!([skill_data("minionLevel", &json!(12))]), 12.0),
        (
            json!([skill_data("minionLevelIsPlayerLevel", &json!(20))]),
            20.0,
        ),
        (
            json!([skill_data("minionLevelIsPlayerLevel", &json!(85))]),
            30.0,
        ),
        (
            json!([skill_data("minionLevelIsEnemyLevel", &json!(true))]),
            7.0,
        ),
    ] {
        world.skill(SUMMON, json!({"base_mods": data}));
        let mut config = ZERO_ENEMY_MITIGATION.to_vec();
        config.push(r#"<Input name="enemyLevel" number="7"/>"#);
        let spec = Spec {
            level: 30,
            groups: SUMMON_GROUP,
            config: &config,
            ..Spec::default()
        };
        let out = world.run_edited(&spec, &[START_NODE], |_| {})?;
        assert_close(out.stat("Minion.TotalDPS"), level * 10.15);
    }
    Ok(())
}

#[test]
fn a_skill_with_a_hostile_minion_summons_one_per_cast() -> TestResult {
    // Penance Mark summons hostile phantasms. Upstream still gives the skill a minion
    // (`CalcActiveSkill.lua:742`) and a count per cast (`CalcOffence.lua:1065`).
    let mut world = World::new()?;
    world.minion("HostileMinion", json!({"hostile": true}));
    world.skill(SUMMON, json!({"minion_list": ["HostileMinion"]}));
    let out = world.run(&group(SUMMON, "", ""))?;
    assert_close(out.stat("SummonedMinionsPerCast"), 1.0);
    Ok(())
}

#[test]
fn the_skills_of_a_gem_share_the_minion_choice_in_full_dps() -> TestResult {
    // Upstream keeps the choice in `srcInstance.skillMinion`, which both skills of a gem write
    // (`CalcActiveSkill.lua:735`). With Vaal Summon Skeletons, both rows of Full DPS use the
    // Skeleton Mage of Summon Skeletons of Mages: 667.19 each.
    let mut world = World::new()?;
    world.minion("StrongMinion", json!({"damage": 2.0}));
    let summon = |minions: &[&str]| {
        json!({"cast_time": 0.75, "skill_types": ["Spell", "Minion", "CreatesMinion"],
            "minion_list": minions, "stat_sets": [{"base_flags": [], "stat_map": {},
            "stat_keys": [], "constant_stats": [], "levels": []}]})
    };
    world.skill("SummonEither", summon(&["TestMinion", "StrongMinion"]));
    world.skill("SummonStrong", summon(&["StrongMinion"]));
    world.secondary_skill("SummonEither", "SummonStrong");
    let out = world.run(&group("SummonEither", "enableGlobal2=\"true\"", ""))?;
    assert_close(out.stat("Minion.TotalDPS"), 101.5);
    // Each skill has a row for itself, without damage, and a row for its minion.
    let rows = out.full_dps_skills.iter().map(|row| row.hit_dps);
    let minions: Vec<_> = rows.filter(|dps| *dps > 0.0).collect();
    assert_eq!(minions, [203.0, 203.0]);
    Ok(())
}
