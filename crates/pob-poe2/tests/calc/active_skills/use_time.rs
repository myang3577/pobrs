//! Skills without a use time, and skill flags that only the stat set gives.

use super::eval_skill;
use crate::common::builders::num;
use crate::common::{eval_build, gem_slot, skill_def};
use serde_json::json;

#[test]
fn skill_with_a_zero_cast_time_has_no_speed() -> Result<(), String> {
    let mut spell = super::spell("SpellTest", &[], &[]);
    spell["cast_time"] = json!(0.0);
    let out = eval_skill(&spell)?;
    assert_eq!(num(&out, "Speed")?, 0.0);
    assert_eq!(num(&out, "Time")?, 0.0);
    assert_eq!(num(&out, "TotalDPS")?, 0.0);
    assert!(num(&out, "AverageDamage")? > 0.0);
    // Upstream sets the cast rate only where the cast time gives the speed (Black Powder Blitz).
    assert_eq!(out.number("CastRate"), None);
    Ok(())
}

#[test]
fn attack_explosion_of_a_herald_hits() -> Result<(), String> {
    // The explosion stat set of a Herald is an attack, although the Herald itself has no use time.
    let types = ["Attack", "Herald", "NoAttackOrCastTime", "OngoingSkill"];
    let mut herald = skill_def(
        "HeraldTest",
        Some(0.0),
        &types,
        &["attack", "area"],
        &json!([]),
    );
    herald["stat_sets"][0]["base_mods"] = json!([super::skill_data("showAverage", &json!(true))]);
    let out = eval_skill(&herald)?;
    let damage = num(&out, "AverageDamage")?;
    assert!(damage > 0.0);
    assert_eq!(num(&out, "Speed")?, 0.0);
    assert!((num(&out, "CombinedDPS")? - damage).abs() < 1e-9);
    Ok(())
}

#[test]
fn a_stat_set_requires_the_attack_flag_to_use_weapon_stats() -> Result<(), String> {
    let skill = skill_def("UtilityTest", Some(1.0), &["Attack"], &[], &json!([]));
    let out = eval_skill(&skill)?;
    assert_eq!(num(&out, "PhysicalStoredCombinedAvg")?, 0.0);
    assert_eq!(num(&out, "AverageDamage")?, 0.0);
    assert_eq!(num(&out, "Speed")?, 1.0);

    // Skills with `nonWeaponAttack` do not derive `attack` and keep their own damage.
    let non_weapon = skill_def(
        "NonWeaponTest",
        Some(1.0),
        &["Attack", "NonWeaponAttack"],
        &["nonWeaponAttack", "area"],
        &json!([{ "key": "min_fire", "value": 50.0 }, { "key": "max_fire", "value": 50.0 }]),
    );
    let out = eval_skill(&non_weapon)?;
    assert_eq!(num(&out, "FireMinBase")?, 50.0);
    assert_eq!(num(&out, "PhysicalMinBase")?, 0.0);
    Ok(())
}

#[test]
fn the_skill_attack_speed_multiplier_scales_the_added_base_attack_time() -> Result<(), String> {
    let mut attack = skill_def("SlowAttack", None, &["Attack"], &["attack"], &json!([]));
    attack["levels"][0]["attack_speed_multiplier"] = json!(-20.0);
    attack["levels"][0]["additional_attack_time"] = json!(0.2);
    let out = eval_skill(&attack)?;
    // An unarmed attack takes 606 ms (the client `Characters` table).
    assert!((num(&out, "Time")? - (0.606 + 0.2) / 0.8).abs() < 1e-9);
    Ok(())
}

#[test]
fn loading_crossbow_ammunition_does_not_deal_attack_damage() -> Result<(), String> {
    let mut ammo = skill_def(
        "LoadAmmunition",
        None,
        &["Attack", "Damage", "CrossbowAmmoSkill"],
        &["attack"],
        &json!([]),
    );
    let line = r#"<Input name="customMods" string="Adds 10 to 20 Fire Damage to Attacks"/>"#;
    let hit = |skill: &serde_json::Value| -> Result<f64, String> {
        let output = eval_build(
            &json!([skill]),
            &json!([]),
            "",
            &gem_slot("LoadAmmunition", false),
            line,
        )?;
        num(&output, "TotalDPS")
    };
    assert!(hit(&ammo)? > 0.0);
    ammo["stat_sets"][0]["cannot_hit"] = json!(true);
    assert_eq!(hit(&ammo)?, 0.0);
    Ok(())
}

#[test]
fn skill_with_a_fixed_cast_time_ignores_speed_and_cooldown() -> Result<(), String> {
    let mods = [
        super::skill_data("fixedCastTime", &json!(true)),
        crate::skills::skill_base_mods::base_mod("Speed", "INC", 100.0),
    ];
    let mut spell = super::spell("SpellTest", &[], &mods);
    spell["cast_time"] = json!(0.5);
    spell["levels"][0]["cooldown"] = json!(8.0);
    let out = eval_skill(&spell)?;
    assert_eq!(num(&out, "Speed")?, 2.0);
    assert_eq!(num(&out, "Time")?, 0.5);
    // Upstream has no cast rate for a fixed cast time (Temporal Rift).
    assert_eq!(out.number("CastRate"), None);
    Ok(())
}

#[test]
fn time_override_outputs_speed_without_a_cast_rate() -> Result<(), String> {
    let mut spell = super::spell(
        "SpellTest",
        &[],
        &[super::skill_data("timeOverride", &json!(0.7))],
    );
    spell["cast_time"] = json!(0.7);
    let out = eval_skill(&spell)?;
    assert_eq!(num(&out, "Time")?, 0.7);
    assert_eq!(num(&out, "Speed")?, 1.0 / 0.7);
    assert_eq!(out.number("CastRate"), None);
    Ok(())
}

#[test]
fn attack_can_use_its_cast_time() -> Result<(), String> {
    let mut attack = skill_def(
        "AttackTest",
        Some(2.0),
        &["Attack"],
        &["attack"],
        &json!([]),
    );
    attack["stat_sets"][0]["base_mods"] = json!([super::skill_data(
        "castTimeOverridesAttackTime",
        &json!(true)
    )]);
    // An unarmed attack takes 0.606 seconds.
    assert_eq!(num(&eval_skill(&attack)?, "Speed")?, 0.5);
    Ok(())
}

#[test]
fn only_a_cooldown_of_a_self_cast_skill_hides_the_average() -> Result<(), String> {
    let combined = |types: &[&str]| -> Result<f64, String> {
        let show = super::skill_data("showAverage", &json!(true));
        let mut spell = super::spell("SpellTest", types, &[show]);
        spell["levels"][0]["cooldown"] = json!(5.0);
        let out = eval_skill(&spell)?;
        Ok(num(&out, "CombinedDPS")? / num(&out, "AverageDamage")?)
    };
    assert!(combined(&[])? < 0.5);
    assert!(combined(&["Triggered"])? >= 1.0);
    Ok(())
}
