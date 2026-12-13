//! Armour Break of the enemy, and armour that an actor can break below zero
//! (`CalcOffence.lua:4451-4459`).

use serde_json::json;

use crate::common::builders::num;
use crate::common::{eval_simple, gem_slot, physical_spell};

const BELOW_ZERO: &str = "You can break enemy Armour to below 0";

/// Average hit of a spell that deals 100 physical damage to an enemy with 1000 armour.
fn average_hit(config: &str, lines: &str) -> Result<f64, String> {
    let spell = physical_spell("PhysSpell", 100.0, 100.0);
    let config = format!(
        r#"<Input name="enemyIsBoss" string="None"/><Input name="enemyArmour" number="1000"/>{config}<Input name="customMods" string="{lines}"/>"#
    );
    num(
        &eval_simple(&json!([spell]), &gem_slot("PhysSpell", false), &config)?,
        "AverageHit",
    )
}

/// Physical damage multiplier of a hit of 100 damage against `armour` (`ARMOUR_RATIO` is 10).
fn armour_mult(armour: f64) -> f64 {
    1.0 - armour / (armour.abs() + 1000.0)
}

#[test]
fn fully_broken_armour_goes_to_the_negative_configured_armour() -> Result<(), String> {
    let broken = r#"<Input name="conditionEnemyArmourBroken" boolean="true"/>"#;
    // Fully broken armour is 0, and takes 25% increased physical damage.
    let normal = average_hit(broken, "")?;
    assert!((normal - 125.0).abs() < 1e-6, "{normal}");
    // Below zero, fully broken armour is -1000: 100 * 1.5 * 1.25.
    let below_zero = average_hit(broken, BELOW_ZERO)?;
    let expected = 100.0 * armour_mult(-1000.0) * 1.25;
    assert!(
        (below_zero - expected).abs() < 1e-6,
        "{below_zero} != {expected}"
    );
    // The broken armour of one calculation does not stay for the next one.
    assert!((average_hit(broken, "")? - normal).abs() < 1e-9);
    Ok(())
}

#[test]
fn armour_break_stacks_go_below_zero_up_to_the_configured_armour() -> Result<(), String> {
    let stacks = |count: u32| {
        format!(
            r#"<Input name="conditionEnemyArmourBroken" boolean="true"/><Input name="multiplierArmourBreak" number="{count}"/>"#
        )
    };
    for (count, normal, below_zero) in [
        (300, 700.0, 700.0),
        (1500, 0.0, -500.0),
        (3000, 0.0, -1000.0),
    ] {
        let found = average_hit(&stacks(count), "")?;
        let expected = 100.0 * armour_mult(normal);
        assert!(
            (found - expected).abs() < 1e-6,
            "{count}: {found} != {expected}"
        );
        let found = average_hit(&stacks(count), BELOW_ZERO)?;
        let expected = 100.0 * armour_mult(below_zero);
        assert!(
            (found - expected).abs() < 1e-6,
            "{count}: {found} != {expected}"
        );
    }
    Ok(())
}
