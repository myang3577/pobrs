//! Level `attackTime` replaces only the off-hand attack rate of dual-wield attacks.

use serde_json::json;

use crate::common::builders::{
    DUAL_MACE_ITEMS, eval_fixture, mapped_skill, num, tree_and_constants, weapon_base,
};
use crate::common::gem_slot;

fn dual_wield_speed(attack_time: Option<f64>) -> Result<f64, String> {
    let (tree, constants) = tree_and_constants(&[])?;
    let mut skill = mapped_skill(
        "DualTimed",
        None,
        &["Attack", "Melee"],
        &["attack", "hit", "melee"],
        &json!([]),
        &json!({}),
    );
    skill["levels"][0]["attack_time"] = json!(attack_time);
    let bases = json!([
        weapon_base("Slow Mace", "One Hand Mace", 50.0, 50.0, 1.0, None),
        weapon_base("Fast Mace", "One Hand Mace", 50.0, 50.0, 3.0, None)
    ]);
    let empty = json!([]);
    let out = eval_fixture(
        &tree,
        &constants,
        (&empty, &bases, &json!([skill])),
        DUAL_MACE_ITEMS,
        &gem_slot("DualTimed", false),
        "",
    )?;
    num(&out, "Speed")
}

#[test]
fn level_attack_time_replaces_the_off_hand_attack_rate() -> Result<(), String> {
    // Off hand 3.0 -> 2.0 attacks per second; combined speed is the harmonic mean with 1.0.
    let speed = dual_wield_speed(Some(500.0))?;
    assert!((speed - 2.0 / 1.5).abs() < 1e-6, "speed {speed}");
    Ok(())
}

#[test]
fn dual_wield_without_attack_time_keeps_the_weapon_rates() -> Result<(), String> {
    let speed = dual_wield_speed(None)?;
    assert!((speed - 1.5).abs() < 1e-6, "speed {speed}");
    Ok(())
}
