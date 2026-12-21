//! Outputs that only skills of one skill type have.

use super::{eval_skill, skill_data, spell};
use crate::common::builders::num;
use crate::common::skill_def;
use crate::skills::skill_base_mods::base_mod;
use serde_json::json;

#[test]
fn curse_delay_divides_by_activation_and_rounds_up_to_a_tick() -> Result<(), String> {
    let mods = [
        skill_data("curseDelay", &json!(1.5)),
        base_mod("CurseActivation", "INC", 25.0),
        base_mod("CurseEffect", "INC", 10.0),
    ];
    let out = eval_skill(&spell("CurseTest", &["AppliesCurse"], &mods))?;
    assert_eq!(num(&out, "CurseDelayBase")?, 1.5);
    // 1.5 / 1.25 = 1.2 seconds, which rounds up to 37 ticks of 0.033 seconds.
    assert!((num(&out, "CurseDelay")? - 1.221).abs() < 1e-9);
    assert!((num(&out, "CurseEffectMod")? - 1.1).abs() < 1e-9);
    Ok(())
}

#[test]
fn mark_and_perfect_timing_have_their_modifiers() -> Result<(), String> {
    let mods = [
        base_mod("MarkEffect", "INC", 30.0),
        base_mod("PerfectTimingBase", "BASE", 0.3),
        base_mod("PerfectTiming", "INC", 50.0),
    ];
    let out = eval_skill(&spell("MarkTest", &["Mark", "PerfectTiming"], &mods))?;
    assert!((num(&out, "MarkEffectMod")? - 1.3).abs() < 1e-9);
    assert!((num(&out, "PerfectTiming")? - 0.45).abs() < 1e-9);
    Ok(())
}

#[test]
fn warcry_effect_scales_with_its_uptime() -> Result<(), String> {
    let mods = [
        skill_data("duration", &json!(4.0)),
        base_mod("WarcryEffect", "INC", 20.0),
    ];
    let mut cry = spell("CryTest", &["Warcry"], &mods);
    cry["stat_sets"][0]["base_flags"] = json!(["warcry", "duration"]);
    cry["levels"][0]["cooldown"] = json!(8.0);
    let out = eval_skill(&cry)?;
    assert!((num(&out, "WarcryCastTime")? - 0.8).abs() < 1e-9);
    let uptime = 4.0 / num(&out, "Cooldown")?;
    assert!((num(&out, "WarcryEffectMod")? - 1.2 * uptime).abs() < 1e-9);
    Ok(())
}

#[test]
fn remnant_gains_scale_with_the_remnant_effect_and_round_down() -> Result<(), String> {
    let mods = [
        base_mod("LifeGainPerRemnant", "BASE", 15.0),
        base_mod("BreachFlameManaLeech", "BASE", 7.0),
        base_mod("RemnantEffect", "INC", 10.0),
    ];
    let out = eval_skill(&spell("RemnantTest", &["GeneratesRemnants"], &mods))?;
    assert_eq!(num(&out, "LifeGainPerRemnant")?, 16.0);
    assert_eq!(num(&out, "BreachFlameManaLeech")?, 7.0);
    assert_eq!(out.number("ManaGainPerRemnant"), None);
    Ok(())
}

#[test]
fn hazard_that_rearms_deals_its_damage_again() -> Result<(), String> {
    let hazard = json!({ "name": "CanCreateHazards", "mod_type": "FLAG", "value": true,
                         "flags": 0, "keyword_flags": 0, "tags": [] });
    let mods = [hazard, base_mod("HazardRearmChance", "BASE", 125.0)];
    let out = eval_skill(&spell("HazardTest", &[], &mods))?;
    assert_eq!(num(&out, "HazardRearmChance")?, 125.0);
    assert!((num(&out, "DpsMultiplier")? - 2.25).abs() < 1e-9);
    Ok(())
}

#[test]
fn tertiary_area_scales_like_the_primary_area() -> Result<(), String> {
    let mods = [
        skill_data("radius", &json!(10.0)),
        skill_data("radiusTertiary", &json!(20.0)),
        base_mod("AreaOfEffect", "INC", 44.0),
    ];
    let out = eval_skill(&spell("AreaTest", &["Area"], &mods))?;
    assert_eq!(num(&out, "AreaOfEffectModTertiary")?, 1.44);
    assert_eq!(num(&out, "AreaOfEffectRadiusTertiary")?, 24.0);
    assert_eq!(out.number("AreaOfEffectRadiusSecondary"), None);
    Ok(())
}

#[test]
fn parry_has_its_debuff_duration_and_range() -> Result<(), String> {
    let mods = [
        skill_data("parryDebuffDuration", &json!(2.0)),
        skill_data("parryRangeProj", &json!(3.5)),
        base_mod("ParryDebuffDuration", "INC", 50.0),
    ];
    let out = eval_skill(&spell("ParryTest", &[], &mods))?;
    assert_eq!(num(&out, "ParryDebuffDuration")?, 3.0);
    assert_eq!(num(&out, "ParryRangeProj")?, 3.5);
    assert_eq!(num(&out, "ParryRangeNonProj")?, 0.0);
    Ok(())
}

#[test]
fn throws_trap_and_triggered_by_trap_receive_trap_keyword_modifiers() -> Result<(), String> {
    let eval = |skill_type: &str, mods: &str| -> Result<pob_poe2::calc::CalcOutput, String> {
        let mut s = spell("TrapSkillTest", &[skill_type, "Cooldown"], &[]);
        s["levels"][0]["cooldown"] = json!(4.0);
        crate::common::eval_simple(
            &json!([s]),
            &crate::common::gem_slot("TrapSkillTest", false),
            &format!(r#"<Input name="customMods" string="{mods}"/>"#),
        )
    };
    let base_trigger = eval("TriggeredByTrap", "")?;
    let buffed_trigger = eval("TriggeredByTrap", "100% increased Trap Damage")?;
    assert!(
        (num(&buffed_trigger, "AverageDamage")? / num(&base_trigger, "AverageDamage")? - 2.0).abs()
            < 1e-6
    );
    let base_throw = eval("ThrowsTrap", "")?;
    let buffed_throw = eval(
        "ThrowsTrap",
        "100% increased Cooldown Recovery Rate for throwing Traps",
    )?;
    assert!((num(&buffed_throw, "Cooldown")? - num(&base_throw, "Cooldown")? / 2.0).abs() < 0.05);
    Ok(())
}

/// Upstream writes these stats of an attack only in the output of each weapon, and those of a
/// spell in the main output (`CalcOffence.lua:2665-2748`).
#[test]
fn an_attack_has_its_hit_stats_only_in_the_output_of_each_weapon() -> Result<(), String> {
    let per_weapon = [
        "Accuracy",
        "CritEffect",
        "PhysicalMinBase",
        "PhysicalSummedMaxBase",
        "EnemyStunDuration",
        "EnemyStunThresholdMod",
        "IgniteChanceOnHit",
    ];
    let attack = skill_def(
        "AttackTest",
        None,
        &["Attack", "Melee"],
        &["attack", "melee"],
        &json!([]),
    );
    let out = eval_skill(&attack)?;
    for key in per_weapon {
        assert_eq!(out.number(key), None, "{key}");
    }
    // The unarmed weapon hits for 2 to 5, and the enemy is stunned for the base 0.35 seconds.
    assert_eq!(num(&out, "MainHand.PhysicalMinBase")?, 2.0);
    assert_eq!(num(&out, "MainHand.PhysicalSummedMaxBase")?, 5.0);
    assert_eq!(num(&out, "MainHand.EnemyStunDuration")?, 0.35);
    assert_eq!(num(&out, "MainHand.EnemyStunThresholdMod")?, 1.0);
    assert!(num(&out, "MainHand.Accuracy")? > 0.0);

    let out = eval_skill(&spell("SpellTest", &[], &[]))?;
    for key in &per_weapon[..6] {
        assert!(out.number(key).is_some(), "{key}");
    }
    assert_eq!(out.number("MainHand.Accuracy"), None);
    Ok(())
}
