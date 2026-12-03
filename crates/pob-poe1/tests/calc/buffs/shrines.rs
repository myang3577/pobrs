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
    let speed = |lines: &'static [&'static str],
                 config: &[&'static str]|
     -> Result<f64, Box<dyn std::error::Error>> {
        let node = Node(2, "Shrines", "notable", lines);
        let spec = Spec {
            nodes: &[2],
            config,
            ..Spec::default()
        };
        Ok(run(&spec, &[START_NODE, node])?.stat("ActionSpeedMod"))
    };
    let using_flask = [r#"<Input name="conditionUsingFlask" boolean="true"/>"#];
    let plain = &["You have Acceleration Shrine Buff"];
    let no_flasks = &["You have Acceleration Shrine Buff while affected by no Flasks"];
    assert_eq!(speed(plain, &[])?, 1.5);
    assert_eq!(speed(no_flasks, &[])?, 1.5);
    // The shrine line is unconditional, but the no-flask wording turns it off during a flask.
    assert_eq!(speed(plain, &using_flask)?, 1.5);
    assert_eq!(speed(no_flasks, &using_flask)?, 1.0);
    Ok(())
}

#[test]
fn config_shrines_enable_lesser_and_blood_shrine_buffs() -> TestResult {
    let (base, _) = life_and_action_speed(&[])?;
    let spec = Spec {
        config: &[
            r#"<Input name="buffLesserMassiveShrine" boolean="true"/>"#,
            r#"<Input name="buffBloodShrineOfBats" boolean="true"/>"#,
        ],
        ..Spec::default()
    };
    let out = run(&spec, &[START_NODE])?;
    assert!((out.stat("Life") - base * 1.2).abs() <= 1.0);
    // One extra curse slot on top of the base limit of one.
    assert_eq!(out.stat("EnemyCurseLimit"), 2.0);
    Ok(())
}
