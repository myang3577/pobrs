//! Base attack speed of shield attacks from the level `attackTime`.

use crate::common::{eval_build, gem_slot, skill_def};
use serde_json::{Value, json};

const SHIELD_ITEMS: &str = "<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: NORMAL\nTower Shield</Item>\
    <ItemSet id=\"1\"><Slot name=\"Weapon 2\" itemId=\"1\"/></ItemSet></Items>";

fn shield_bases() -> Value {
    json!([{
        "name": "Tower Shield", "item_type": "Shield", "tags": [], "req_level": 1,
        "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false,
        "armour": {
            "armour_min": 50.0, "armour_max": 50.0, "evasion_min": 0.0, "evasion_max": 0.0,
            "energy_shield_min": 0.0, "energy_shield_max": 0.0, "ward_min": 0.0, "ward_max": 0.0,
            "block_chance": 26.0, "movement_penalty": 0.0
        }
    }])
}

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
