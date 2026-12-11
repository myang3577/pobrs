//! Base attack speed of shield attacks from the level `attackTime`.

use crate::common::{SHIELD_ITEMS, eval_build, gem_slot, shield_bases, skill_def};
use serde_json::{Value, json};

fn shield_attack(attack_time: Option<f64>) -> Value {
    let mut skill = skill_def(
        "ShieldWallTest",
        Some(1.0),
        &["Attack", "Melee", "RequiresShield", "NonWeaponAttack"],
        &["attack", "melee", "shieldAttack"],
        &json!([]),
    );
    skill["levels"][0]["attack_time"] = json!(attack_time);
    skill
}

fn speed(attack_time: Option<f64>) -> Result<f64, String> {
    let skills = json!([shield_attack(attack_time)]);
    let out = eval_build(
        &skills,
        &shield_bases(),
        SHIELD_ITEMS,
        &gem_slot("ShieldWallTest", false),
        "",
    )?;
    out.number("Speed")
        .ok_or_else(|| "missing Speed output".to_owned())
}

#[test]
fn level_attack_time_sets_the_shield_attack_base_speed() -> Result<(), String> {
    assert_eq!(speed(Some(1250.0))?, 0.8);
    assert_eq!(speed(Some(800.0))?, 1.25);
    Ok(())
}

#[test]
fn shield_attack_without_attack_time_uses_the_default_rate() -> Result<(), String> {
    assert_eq!(speed(None)?, 1.2);
    Ok(())
}
