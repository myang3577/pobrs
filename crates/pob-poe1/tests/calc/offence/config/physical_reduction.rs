use crate::calc::fixtures::{START_NODE, rusted_sword};
use crate::{Node, Spec, TestResult, run};

/// Average hit of `TestStrike` against an enemy with `armour`, with the mode `mode` of the chance
/// to ignore physical damage reduction and the passive lines `lines`.
fn armoured_hit(
    armour: u32,
    mode: &str,
    lines: &'static [&'static str],
) -> Result<f64, Box<dyn std::error::Error>> {
    let gear = rusted_sword();
    let armour = format!(r#"<Input name="enemyArmour" number="{armour}"/>"#);
    let mode = format!(
        r#"<Input name="ChanceToIgnoreEnemyPhysicalDamageReductionMode" string="{mode}"/>"#
    );
    let spec = Spec {
        gear: &gear,
        skill: true,
        config: &[&armour, &mode],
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
    let without = armoured_hit(1000, "AVERAGE", &[])?;
    let average = armoured_hit(1000, "AVERAGE", &[LINE])?;
    assert_eq!(armoured_hit(1000, "MIN", &[LINE])?, without);
    let maximum = armoured_hit(1000, "MAX", &[LINE])?;
    assert_eq!(maximum, armoured_hit(0, "AVERAGE", &[])?);
    assert!(
        without < average && average < maximum,
        "{without} {average} {maximum}"
    );
    Ok(())
}
