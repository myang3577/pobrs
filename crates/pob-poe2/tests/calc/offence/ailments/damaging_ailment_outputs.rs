//! Outputs of Bleed and Poison: ailments without damage, and durations.

use crate::common::builders::num;
use crate::common::{eval_simple, gem_slot, skill_def};
use crate::skills::skill_base_mods::base_mod;
use pob_poe2::calc::CalcOutput;
use serde_json::{Value, json};

/// A fire or physical spell that deals 100 damage, with `mods`.
fn cast(kind: &str, mods: &[Value]) -> Result<CalcOutput, String> {
    let mut skill = skill_def(
        "Nova",
        Some(1.0),
        &["Spell", "Damage"],
        &["spell", "hit"],
        &json!([
            { "key": format!("min_{kind}"), "value": 100.0 },
            { "key": format!("max_{kind}"), "value": 100.0 }
        ]),
    );
    skill["stat_sets"][0]["base_mods"] = json!(mods);
    eval_simple(&json!([skill]), &gem_slot("Nova", false), "")
}

#[test]
fn bleeding_without_physical_damage_has_a_chance_and_no_damage() -> Result<(), String> {
    let chance = [base_mod("BleedChance", "BASE", 40.0)];
    let out = cast("fire", &chance)?;
    assert_eq!(num(&out, "BleedChance")?, 40.0);
    assert_eq!(num(&out, "BleedDuration")?, 5.0);
    assert_eq!(num(&out, "BleedPhysicalMax")?, 0.0);
    assert_eq!(out.number("BleedDPS"), None);
    let physical = cast("phys", &chance)?;
    assert_eq!(num(&physical, "BleedPhysicalMax")?, 100.0);
    assert!(num(&physical, "BleedDPS")? > 0.0);
    Ok(())
}

#[test]
fn poison_can_last_as_long_as_the_skill() -> Result<(), String> {
    let data = |key: &str, value: &Value| {
        json!({ "name": "SkillData", "mod_type": "LIST", "value": { "key": key, "value": value },
                "flags": 0, "keyword_flags": 0, "tags": [] })
    };
    let mods = [
        base_mod("PoisonChance", "BASE", 100.0),
        base_mod("Duration", "INC", 50.0),
        data("duration", &json!(4.0)),
        data("poisonDurationIsSkillDuration", &json!(true)),
    ];
    assert_eq!(num(&cast("phys", &mods)?, "PoisonDuration")?, 6.0);
    // Without it, poison has its own duration, which skill duration does not change.
    assert_eq!(num(&cast("phys", &mods[..3])?, "PoisonDuration")?, 2.0);
    Ok(())
}
