//! Ancestral Boosts of attacks, such as the ones of Fist of War.

use super::eval_skill;
use crate::common::builders::{mod_json, num};
use crate::common::skill_def;
use crate::skills::skill_base_mods::base_mod;
use pob_poe2::calc::CalcOutput;
use serde_json::{Value, json};

fn flag(name: &str) -> Value {
    mod_json(name, "FLAG", &json!(true), &json!([]))
}

/// Evaluates an Ancestrally Boosted attack that takes one second.
fn eval_attack(types: &[&str], mods: &[Value]) -> Result<CalcOutput, String> {
    let all_types: Vec<&str> = ["Attack", "Area"].iter().chain(types).copied().collect();
    let flags = ["attack", "melee", "area"];
    let mut attack = skill_def("AttackTest", Some(1.0), &all_types, &flags, &json!([]));
    let speed = super::skill_data("castTimeOverridesAttackTime", &json!(true));
    let mut base_mods = mods.to_vec();
    base_mods.extend([flag("Condition:AncestrallyBoosted"), speed]);
    attack["stat_sets"][0]["base_mods"] = json!(base_mods);
    eval_skill(&attack)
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
