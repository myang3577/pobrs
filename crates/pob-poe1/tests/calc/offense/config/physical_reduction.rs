use crate::calc::fixtures::{START_NODE, rusted_sword};
use crate::{Node, Spec, TestResult, run};

/// Average hit of `TestStrike` against an enemy with `armor`, with the mode `mode` of the chance
/// to ignore physical damage reduction and the passive lines `lines`.
fn armored_hit(
    armor: u32,
    mode: &str,
    lines: &'static [&'static str],
) -> Result<f64, Box<dyn std::error::Error>> {
    let gear = rusted_sword();
    let armor = format!(r#"<Input name="enemyArmour" number="{armor}"/>"#);
    let mode = format!(
        r#"<Input name="ChanceToIgnoreEnemyPhysicalDamageReductionMode" string="{mode}"/>"#
    );
    let spec = Spec {
        gear: &gear,
        skill: true,
        config: &[&armor, &mode],
        nodes: &[2],
        ..Spec::default()
    };
    let nodes = [START_NODE, Node(2, "Ignore", "notable", lines)];
    Ok(run(&spec, &nodes)?.stat("AverageHit"))
}

#[test]
fn the_mode_of_the_chance_to_ignore_physical_damage_reduction() -> TestResult {
    // `CalcOffence.lua:3559-3565`. Upstream applies the line without Sacrificial Zeal. On the bow
    // base build, the minimum mode gives the damage without the line, and the maximum mode 312.09.
    const LINE: &str = "Hits have 50% chance to ignore Enemy Physical Damage Reduction while you \
        have Sacrificial Zeal";
    let without = armored_hit(1000, "AVERAGE", &[])?;
    let average = armored_hit(1000, "AVERAGE", &[LINE])?;
    assert_eq!(armored_hit(1000, "MIN", &[LINE])?, without);
    let maximum = armored_hit(1000, "MAX", &[LINE])?;
    assert_eq!(maximum, armored_hit(0, "AVERAGE", &[])?);
    assert!(
        without < average && average < maximum,
        "{without} {average} {maximum}"
    );
    Ok(())
}
