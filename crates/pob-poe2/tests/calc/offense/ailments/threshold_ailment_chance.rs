//! Chances of ignite and shock from the damage of a hit.

use pob_poe2::calc::CalcOutput;
use serde_json::json;

use crate::common::builders::num;
use crate::common::{eval_simple, gem_slot, skill_def};

/// Config of an enemy without resistances. The ailment threshold of the fixtures is 100.
const NO_RESIST: &str =
    r#"<Input name="enemyFireResist" number="0"/><Input name="enemyLightningResist" number="0"/>"#;
const HALF_RESIST: &str = r#"<Input name="enemyFireResist" number="50"/><Input name="enemyLightningResist" number="50"/>"#;

fn cast(element: &str, damage: f64, time: f64, config: &str) -> Result<CalcOutput, String> {
    let skill = skill_def(
        "Nova",
        Some(time),
        &["Spell", "Damage"],
        &["spell", "hit"],
        &json!([
            { "key": format!("min_{element}"), "value": damage },
            { "key": format!("max_{element}"), "value": damage }
        ]),
    );
    eval_simple(&json!([skill]), &gem_slot("Nova", false), config)
}

#[test]
fn flammability_of_the_hits_of_the_last_8_seconds_adds_up() -> Result<(), String> {
    // A hit of 5 damage inflicts 1% flammability.
    for (time, chance) in [(16.0, 1.0), (8.0, 1.0), (1.0, 8.0), (0.5, 16.0)] {
        let out = cast("fire", 5.0, time, NO_RESIST)?;
        let found = num(&out, "IgniteChanceOnHit")?;
        assert!((found - chance).abs() < 1e-9, "{time} s: {found}");
    }
    Ok(())
}

#[test]
fn ignite_chance_is_capped_at_100_percent() -> Result<(), String> {
    let out = cast("fire", 100.0, 1.0, NO_RESIST)?;
    assert_eq!(num(&out, "IgniteChanceOnHit")?, 100.0);
    Ok(())
}

#[test]
fn shock_chance_scales_from_the_damage_after_mitigation() -> Result<(), String> {
    // A hit of 100 damage before mitigation.
    let full = cast("lightning", 100.0, 1.0, NO_RESIST)?;
    assert!((num(&full, "ShockChanceOnHit")? - 25.0).abs() < 1e-9);
    let resisted = cast("lightning", 100.0, 1.0, HALF_RESIST)?;
    assert!((num(&resisted, "ShockChanceOnHit")? - 12.5).abs() < 1e-9);
    assert!((num(&resisted, "ShockLightningMax")? - 50.0).abs() < 1e-9);
    assert!((num(&resisted, "LightningEffMult")? - 0.5).abs() < 1e-9);
    Ok(())
}

#[test]
fn ignite_chance_scales_from_the_damage_before_mitigation() -> Result<(), String> {
    let out = cast("fire", 5.0, 16.0, HALF_RESIST)?;
    assert!((num(&out, "IgniteChanceOnHit")? - 1.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn freeze_duration_modifier_is_set_for_a_skill_that_cannot_freeze() -> Result<(), String> {
    let plain = cast("fire", 5.0, 1.0, NO_RESIST)?;
    assert_eq!(num(&plain, "FreezeDurationMod")?, 1.0);
    let longer = r#"<Input name="customMods" string="20% increased Freeze Duration on Enemies"/>"#;
    let out = cast("fire", 5.0, 1.0, longer)?;
    assert!((num(&out, "FreezeDurationMod")? - 1.2).abs() < 1e-9);
    Ok(())
}
