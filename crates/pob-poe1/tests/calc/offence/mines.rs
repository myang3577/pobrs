//! Mines: laying time, detonation radius, and aura radius (`CalcOffence.lua:1352-1412`).

use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::Poe1CalcOutput;
use serde_json::json;

use crate::calc::fixtures::{
    START_NODE, assert_close, bundle_with_types, eval_bundle, set_skill_data,
};
use crate::{Gear, Node, Spec, TestResult, item};

fn mine_with(
    types: &[&str],
    stats: &'static [&'static str],
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    eval_mine_bundle(&bundle_with_types(types)?, stats)
}

#[test]
fn mine_laying_time_uses_the_base_time_and_throwing_speed() -> TestResult {
    let out = mine_with(&["RemoteMined"], &[])?;
    assert_close(out.stat("MineLayingTime"), 0.3);
    assert_close(out.stat("MineLayingSpeed"), 1.0 / 0.3);
    let faster = mine_with(&["RemoteMined"], &["100% increased Mine Throwing Speed"])?;
    assert_close(faster.stat("MineLayingTime"), 0.15);
    Ok(())
}

#[test]
fn skills_that_are_not_mines_have_no_mine_outputs() -> TestResult {
    let out = mine_with(&[], &[])?;
    for stat in [
        "MineLayingTime",
        "MineDetonationRadius",
        "MineAuraRadius",
        "MineAuraRadiusMetre",
    ] {
        assert!(!out.stats.contains_key(stat), "{stat}");
    }
    Ok(())
}

#[test]
fn mine_detonation_radius_ignores_skill_area_of_effect() -> TestResult {
    let out = mine_with(&["RemoteMined"], &["20% increased Area of Effect"])?;
    assert_eq!(out.stat("MineDetonationRadius"), 60.0);
    assert_eq!(out.stat("MineDetonationRadiusMetre"), 6.0);
    assert!(!out.stats.contains_key("MineAuraRadius"));
    Ok(())
}

#[test]
fn mine_aura_radius_scales_with_skill_area_of_effect() -> TestResult {
    let plain = mine_with(&["RemoteMined", "Aura"], &[])?;
    assert_eq!(plain.stat("MineAuraRadius"), 35.0);
    assert_eq!(plain.stat("MineAuraRadiusMetre"), 3.5);
    let wide = mine_with(&["RemoteMined", "Aura"], &["20% increased Area of Effect"])?;
    let area = wide.stat("AreaOfEffectMod");
    assert!(area > 1.0);
    let expected = (35.0 * (100.0 * area.sqrt()).floor() / 100.0).floor();
    assert_eq!(wide.stat("MineAuraRadius"), expected);
    assert!(expected > 35.0);
    Ok(())
}

fn eval_mine_bundle(
    bundle: &GameDataBundle,
    stats: &'static [&'static str],
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0", "Physical Damage: 15"]),
    }];
    let spec = Spec {
        gear: &gear,
        skill: true,
        nodes: &[2],
        ..Spec::default()
    };
    let node = Node(2, "Test", "notable", stats);
    eval_bundle(&spec, &[START_NODE, node], bundle, false)
}

#[test]
fn cooldownless_mine_clears_show_average_while_cooldown_mine_keeps_it() -> TestResult {
    let mut bundle = bundle_with_types(&["RemoteMined"])?;
    set_skill_data(&mut bundle, "TestStrike", "showAverage", &json!(true))?;

    let no_cd = eval_mine_bundle(&bundle, &[])?;
    assert!(no_cd.stat("TotalDPS") > no_cd.stat("AverageDamage") * 2.0);
    assert_close(no_cd.stat("CombinedAvg"), no_cd.stat("TotalDPS"));
    assert_close(no_cd.stat("WithBleedDPS"), no_cd.stat("TotalDPS"));

    let skill = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "TestStrike")
        .ok_or("missing TestStrike")?;
    for level in &mut skill.levels {
        level.cooldown = Some(2.0);
    }
    let with_cd = eval_mine_bundle(&bundle, &[])?;
    assert_close(with_cd.stat("CombinedAvg"), with_cd.stat("AverageDamage"));
    Ok(())
}

#[test]
fn mine_life_per_second_cost_uses_mine_laying_speed() -> TestResult {
    let mut bundle = bundle_with_types(&["RemoteMined"])?;
    let skill = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "TestStrike")
        .ok_or("missing TestStrike")?;
    for level in &mut skill.levels {
        level.cost.insert("Life".to_owned(), 100.0);
    }
    skill.base_mods.push(serde_json::from_value(json!({
        "name": "MineThrowCount",
        "mod_type": "BASE",
        "value": 1.0,
        "flags": 0,
        "keyword_flags": 0,
        "tags": []
    }))?);
    // Throwing an additional mine doubles `Speed` relative to `MineLayingSpeed`; per-second cost
    // uses `MineLayingSpeed` (cost per throw), not `Speed`.
    let out = eval_mine_bundle(&bundle, &[])?;
    assert_close(out.stat("MineThrowCount"), 2.0);
    assert_close(out.stat("Speed"), out.stat("MineLayingSpeed") * 2.0);
    assert_close(out.stat("LifeCost"), 100.0);
    assert_close(
        out.stat("LifePerSecondCost"),
        100.0 * out.stat("MineLayingSpeed"),
    );
    Ok(())
}
