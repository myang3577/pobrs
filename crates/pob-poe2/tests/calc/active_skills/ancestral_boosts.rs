//! Ancestral Boosts of attacks, such as the ones of Fist of War.

use super::eval_skill;
use crate::common::builders::{mod_json, num};
use crate::common::skill_def;
use crate::common::{calcs_output, gem_slot};
use crate::skills::skill_base_mods::base_mod;
use pob_poe2::calc::CalcOutput;
use serde_json::{Value, json};

fn flag(name: &str) -> Value {
    mod_json(name, "FLAG", &json!(true), &json!([]))
}

/// An Ancestrally Boosted attack that takes one second.
fn attack(types: &[&str], mods: &[Value]) -> Value {
    let all_types: Vec<&str> = ["Attack", "Area"].iter().chain(types).copied().collect();
    let flags = ["attack", "melee", "area"];
    let mut attack = skill_def("AttackTest", Some(1.0), &all_types, &flags, &json!([]));
    let speed = super::skill_data("castTimeOverridesAttackTime", &json!(true));
    let mut base_mods = mods.to_vec();
    base_mods.extend([flag("Condition:AncestrallyBoosted"), speed]);
    attack["stat_sets"][0]["base_mods"] = json!(base_mods);
    attack
}

fn eval_attack(types: &[&str], mods: &[Value]) -> Result<CalcOutput, String> {
    eval_skill(&attack(types, mods))
}

#[test]
fn fist_of_war_boosts_the_slams_that_its_cooldown_permits() -> Result<(), String> {
    let cooldown = base_mod("FistOfWarCooldown", "BASE", 5.0);
    let out = eval_attack(&["Slam"], std::slice::from_ref(&cooldown))?;
    assert_eq!(num(&out, "BoostedAttackUptimeRatio")?, 20.0);
    assert_eq!(num(&out, "FistOfWarDamageMultiplier")?, 0.3);
    assert!((num(&out, "FistOfWarDamageEffect")? - 1.06).abs() < 1e-9);
    // 25% increased area for 20% of the slams.
    assert_eq!(num(&out, "AreaOfEffectMod")?, 1.05);

    let strike = eval_attack(&[], &[cooldown])?;
    assert_eq!(num(&strike, "BoostedAttackUptimeRatio")?, 0.0);
    Ok(())
}

#[test]
fn ancestral_empowerment_adds_the_uptime_of_fist_of_war() -> Result<(), String> {
    let mods = [
        base_mod("FistOfWarCooldown", "BASE", 5.0),
        flag("AncestralEmpowerment"),
    ];
    let out = eval_attack(&["Slam"], &mods)?;
    assert_eq!(num(&out, "AncestralEmpowermentCombinedUptimeRatio")?, 70.0);
    assert_eq!(num(&out, "BoostedAttackUptimeRatio")?, 70.0);

    let out = eval_attack(&["Slam"], &mods[1..])?;
    assert_eq!(num(&out, "AncestralEmpowermentUptimeRatio")?, 50.0);
    Ok(())
}

#[test]
fn boosted_attacks_gain_the_damage_of_ancestral_boosts() -> Result<(), String> {
    let cooldown = base_mod("AncestralCallCooldown", "BASE", 2.0);
    let damage = base_mod("AncestralBoostDamage", "INC", 100.0);
    let boosted = eval_attack(&[], &[cooldown, damage])?;
    // Half of the attacks have 100% increased damage.
    let increased = eval_attack(&[], &[base_mod("Damage", "INC", 50.0)])?;
    assert_eq!(
        num(&boosted, "AverageDamage")?,
        num(&increased, "AverageDamage")?
    );
    Ok(())
}

#[test]
fn the_breakdowns_show_the_uptime_and_the_effect_of_each_boost() -> Result<(), String> {
    let lines = |mods: &[Value], name: &str| -> Result<Vec<String>, String> {
        let data = json!({ "skills": [attack(&["Slam"], mods)] });
        let out = calcs_output(&data, "", &gem_slot("AttackTest", false), "")?;
        Ok(out.breakdowns.map_or_default(|b| b.lines_of(name).to_vec()))
    };
    // `calcAncestralBoost` and `calcCombinedAncestralBoost` (`CalcOffence.lua:3495-3573`).
    let fist = [base_mod("FistOfWarCooldown", "BASE", 5.0)];
    assert_eq!(
        lines(&fist, "FistOfWarUptimeRatio")?,
        [
            "min( (1 / 1.00) ^8(second per attack)",
            "/ 5.00, 1) ^8(fist of war cooldown)",
            "= 20%",
        ]
    );
    assert_eq!(
        lines(&fist, "AvgFistOfWarDamageEffect")?,
        [
            "1 + (0.30 ^8(fist of war damage multiplier)",
            "x 0.20) ^8(fist of war uptime ratio)",
            "= 1.06",
        ]
    );
    let combined = [fist[0].clone(), flag("AncestralEmpowerment")];
    assert_eq!(
        lines(&combined, "AncestralEmpowermentCombinedUptimeRatio")?,
        [
            "min( (1 / 1.00) ^8(second per attack)",
            "/ 2.00, 1) ^8(ancestral empowerment cooldown)",
            "+",
            "min( (1 / 1.00) ^8(second per attack)",
            "/ 5.00, 1) ^8(fist of war cooldown)",
            "capped at 100%",
            "= 70%",
        ]
    );
    assert_eq!(
        lines(&combined, "AvgAncestralEmpowermentCombinedDamageEffect")?,
        [
            "1 + (0.30 x 0.70) ^8(combined ancestral boost damage multiplier x uptime ratio)",
            "= 1.21",
        ]
    );
    Ok(())
}
