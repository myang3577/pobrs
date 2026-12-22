//! Hostile minions, such as the phantasms of Penance Mark, which are on the side of the enemy
//! (`CalcActiveSkill.lua:747-765`, `CalcPerform.lua:1199-1210` and `2019-2030`).

use std::collections::BTreeMap;

use pob_data_gen::constants::LevelMultipliers;
use serde_json::json;

use super::fixtures::{World, ZERO_ENEMY_MITIGATION, group};
use crate::calc::fixtures::{START_NODE, assert_close};
use crate::{Spec, TestResult};

const MARK: &str = "MarkTest";

/// The life of the minion of a skill that summons `TestMinion`, hostile or not, with the custom
/// modifier `line`.
fn minion_life(hostile: bool, line: &str) -> Result<f64, Box<dyn std::error::Error>> {
    minion_life_in(World::new()?, hostile, line)
}

/// [`minion_life`] with the game data and constants of `world`.
fn minion_life_in(
    mut world: World,
    hostile: bool,
    line: &str,
) -> Result<f64, Box<dyn std::error::Error>> {
    world.minion("Phantasm", json!({ "hostile": hostile }));
    world.skill(
        MARK,
        json!({"skill_types": ["Spell", "Mark", "Minion"], "minion_list": ["Phantasm"],
            "stat_sets": [{"base_flags": ["spell"], "stat_map": {}, "stat_keys": [],
                "constant_stats": [], "levels": []}]}),
    );
    let groups = group(MARK, "", "");
    let custom = format!(r#"<Input name="customMods" string="{line}"/>"#);
    let config = [
        ZERO_ENEMY_MITIGATION[0],
        ZERO_ENEMY_MITIGATION[1],
        r#"<Input name="enemyLevel" number="84"/>"#,
        &custom,
    ];
    let spec = Spec {
        groups: &groups,
        config: &config,
        ..Spec::default()
    };
    let out = world.run_edited(&spec, &[START_NODE], |_| {})?;
    Ok(out.stat("Minion.Life"))
}

#[test]
fn a_hostile_minion_has_the_life_of_a_monster_of_the_map_level() -> TestResult {
    // The monster life table has 50 and the ally one 100, and the minion has twice the life. At
    // enemy level 84, `data.mapLevelLifeMult` is 2.17: 50 * 2 * 2.17 = 217.
    assert_close(minion_life(true, "")?, 217.0);
    assert_close(minion_life(false, "")?, 200.0);
    Ok(())
}

#[test]
fn the_map_level_life_multiplier_comes_from_the_exported_constants() -> TestResult {
    let mut world = World::new()?;
    world.constants.map_level_multipliers.life =
        LevelMultipliers::try_from(BTreeMap::from([(84, 3.0)]))?;
    // 50 * 2 * 3 = 300.
    assert_close(minion_life_in(world, true, "")?, 300.0);
    Ok(())
}

#[test]
fn a_hostile_minion_has_no_minion_modifiers_of_the_player() -> TestResult {
    let line = "Minions have 50% increased maximum Life";
    assert_close(minion_life(true, line)?, 217.0);
    assert_close(minion_life(false, line)?, 300.0);
    Ok(())
}
