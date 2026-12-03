//! Shrine buffs from item and tree lines (`doActorShrineBuffs` in `CalcPerform.lua`).

use crate::calc::fixtures::START_NODE;
use crate::{Node, Spec, TestResult, run};

fn life_and_action_speed(
    lines: &'static [&'static str],
) -> Result<(f64, f64), Box<dyn std::error::Error>> {
    let node = Node(2, "Shrines", "notable", lines);
    let out = run(
        &Spec {
            nodes: &[2],
            ..Spec::default()
        },
        &[START_NODE, node],
    )?;
    Ok((out.stat("Life"), out.stat("ActionSpeedMod")))
}

#[test]
fn massive_shrine_adds_increased_life_scaled_by_shrine_effect() -> TestResult {
    let (base, _) = life_and_action_speed(&[])?;
    let (plain, _) = life_and_action_speed(&["You have Massive Shrine Buff"])?;
    assert!((plain - base * 1.4).abs() <= 1.0, "{plain} vs {base}");
    let (scaled, _) = life_and_action_speed(&[
        "You have Massive Shrine Buff",
        "100% increased Effect of Shrine Buffs on you",
    ])?;
    assert!((scaled - base * 1.8).abs() <= 1.0, "{scaled} vs {base}");
    Ok(())
}

#[test]
fn lesser_shrine_does_not_stack_with_its_regular_shrine() -> TestResult {
    let (base, _) = life_and_action_speed(&[])?;
    let (lesser, _) = life_and_action_speed(&["You have Lesser Massive Shrine Buff"])?;
    assert!((lesser - base * 1.2).abs() <= 1.0, "{lesser} vs {base}");
    let (both, _) = life_and_action_speed(&[
        "You have Lesser Massive Shrine Buff",
        "You have Massive Shrine Buff",
    ])?;
    assert!((both - base * 1.4).abs() <= 1.0, "{both} vs {base}");
    Ok(())
}

#[test]
fn acceleration_shrine_needs_no_flask_when_the_line_says_so() -> TestResult {
    let (_, speed) = life_and_action_speed(&["You have Acceleration Shrine Buff"])?;
    assert_eq!(speed, 1.5);
    let (_, speed) =
        life_and_action_speed(&["You have Acceleration Shrine Buff while affected by no Flasks"])?;
    assert_eq!(speed, 1.5);
    Ok(())
}
