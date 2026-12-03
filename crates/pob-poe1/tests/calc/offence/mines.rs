//! Mines: laying time, detonation radius, and aura radius (`CalcOffence.lua:1352-1412`).

use pob_poe1::calc::Poe1CalcOutput;

use crate::calc::fixtures::{START_NODE, assert_close, bundle_with_types, eval_bundle};
use crate::{Gear, Node, Spec, TestResult, item};

fn mine_with(
    types: &[&str],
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
    eval_bundle(
        &spec,
        &[START_NODE, node],
        &bundle_with_types(types)?,
        false,
    )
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
