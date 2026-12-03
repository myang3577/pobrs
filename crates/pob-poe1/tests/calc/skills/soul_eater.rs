//! Soul Eater stacks grant attack and cast speed (`CalcPerform.lua:984-988`).

use crate::{Node, Spec, TestResult, run};

use crate::calc::fixtures::START_NODE;

const GROUP: &str = r#"<Skill enabled="true" mainActiveSkill="1" slot=""><Gem nameSpec="TestStrike" level="1" quality="0" enabled="true" count="1"/></Skill>"#;

fn speed(
    config: &[&str],
    lines: &'static [&'static str],
) -> Result<f64, Box<dyn std::error::Error>> {
    let node = Node(2, "Souls", "notable", lines);
    let out = run(
        &Spec {
            nodes: &[2],
            groups: GROUP,
            config,
            ..Spec::default()
        },
        &[START_NODE, node],
    )?;
    Ok(out.stat("Speed"))
}

const STACKS: &str = r#"<Input name="multiplierSoulEater" number="10"/>"#;
const CAN_HAVE: &str = r#"<Input name="conditionCanHaveSoulEater" boolean="true"/>"#;

#[test]
fn soul_eater_stacks_add_five_percent_speed_each() -> TestResult {
    let without = speed(&[STACKS], &[])?;
    let with = speed(&[CAN_HAVE, STACKS], &[])?;
    assert!((with / without - 1.5).abs() < 1e-6, "{with} vs {without}");
    Ok(())
}

#[test]
fn soul_eater_stacks_stop_at_the_maximum() -> TestResult {
    let base = speed(&[], &[])?;
    let capped = speed(
        &[
            CAN_HAVE,
            r#"<Input name="multiplierSoulEater" number="100"/>"#,
        ],
        &[],
    )?;
    // The base maximum is 45 stacks.
    assert!((capped / base - 3.25).abs() < 1e-6, "{capped} vs {base}");
    let more = speed(
        &[
            CAN_HAVE,
            r#"<Input name="multiplierSoulEater" number="100"/>"#,
        ],
        &["+5 to maximum number of eaten souls"],
    )?;
    assert!((more / base - 3.5).abs() < 1e-6, "{more} vs {base}");
    Ok(())
}
