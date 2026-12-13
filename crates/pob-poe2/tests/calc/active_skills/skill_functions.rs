//! Skills with a `preDamageFunc` in the upstream data.

use super::{eval_skill, skill_data, spell};
use crate::common::builders::num;
use crate::common::skill_def;
use crate::skills::skill_base_mods::base_mod;
use pob_poe2::calc::CalcOutput;
use serde_json::{Value, json};

/// A spell with the id and the name of an upstream skill, and at least `stages` stages.
fn staged(id: &str, name: &str, stages: f64, mods: &[Value]) -> Result<CalcOutput, String> {
    let tag = name.replace(' ', "");
    let mut all = vec![
        base_mod(&format!("Multiplier:{tag}MaxStages"), "BASE", 20.0),
        base_mod(
            &format!("Multiplier:{tag}MinimumStage"),
            "BASE",
            stages - 1.0,
        ),
    ];
    all.extend(mods.iter().cloned());
    let mut skill = spell(id, &["Channel"], &all);
    skill["name"] = json!(name);
    eval_skill(&skill)
}

#[test]
fn supercharged_slam_hits_after_all_stages() -> Result<(), String> {
    let out = staged("SuperchargedSlamPlayer", "Supercharged Slam", 3.0, &[])?;
    assert_eq!(num(&out, "ChannelTime")?, 3.0);
    assert_eq!(num(&out, "HitTime")?, 3.0);
    Ok(())
}

#[test]
fn flameblast_channels_for_each_stage_for_at_least_the_minimum_time() -> Result<(), String> {
    let out = staged("FlameblastPlayer", "Flameblast", 10.0, &[])?;
    assert_eq!(num(&out, "ChannelTime")?, 10.0);
    assert_eq!(out.number("HitTime"), None);
    let minimum = skill_data("minChannelTime", &json!(12.0));
    let out = staged("FlameblastPlayer", "Flameblast", 10.0, &[minimum])?;
    assert_eq!(num(&out, "ChannelTime")?, 12.0);
    Ok(())
}

#[test]
fn bonestorm_fires_all_stages_in_volleys() -> Result<(), String> {
    // The character has one projectile.
    let projectiles = base_mod("ProjectileCount", "BASE", 2.0);
    let out = staged("BonestormPlayer", "Bonestorm", 7.0, &[projectiles])?;
    // Seven spikes need three volleys of three projectiles, and each spike hits.
    assert_eq!(num(&out, "ChannelTime")?, 3.0);
    assert_eq!(num(&out, "HitTime")?, 3.0);
    assert_eq!(num(&out, "DpsMultiplier")?, 7.0);
    Ok(())
}

#[test]
fn shield_charge_and_plasma_blast_channel_for_one_use_time() -> Result<(), String> {
    let charge = eval_skill(&spell("ShieldChargePlayer", &["Channel"], &[]))?;
    assert_eq!(num(&charge, "ChannelTime")?, 1.0);
    assert_eq!(num(&charge, "HitTime")?, 1.0);
    let blast = eval_skill(&spell("PlasmaBlastPlayer", &["Channel"], &[]))?;
    assert_eq!(num(&blast, "ChannelTime")?, 1.0);
    assert_eq!(blast.number("HitTime"), None);
    Ok(())
}

#[test]
fn flicker_strike_hits_once_more_for_each_charge() -> Result<(), String> {
    let strikes = base_mod("AdditionalFlickersPerPowerCharge", "BASE", 6.0);
    let out = eval_skill(&spell("FlickerStrikePlayer", &[], &[strikes]))?;
    assert_eq!(num(&out, "AverageBurstHits")?, 7.0);
    let single = eval_skill(&spell("FlickerStrikePlayer", &[], &[]))?;
    assert_eq!(num(&single, "AverageBurstHits")?, 1.0);
    Ok(())
}

#[test]
fn only_the_additional_flicker_strikes_attack_faster() -> Result<(), String> {
    let speed = |mods: &[Value]| -> Result<f64, String> {
        let mut attack = skill_def(
            "FlickerStrikePlayer",
            Some(1.0),
            &["Attack", "Melee"],
            &["attack", "melee", "hit"],
            &json!([]),
        );
        attack["stat_sets"][0]["base_mods"] = json!(mods);
        num(&eval_skill(&attack)?, "Speed")
    };
    let single = speed(&[])?;
    let strikes = base_mod("AdditionalFlickersPerPowerCharge", "BASE", 4.0);
    // Four strikes with 285% more Attack Speed after the first strike. The more multiplier
    // rounds to two places.
    let expected = 5.0 / (1.0 + 4.0 / 3.85);
    let ratio = speed(&[strikes])? / single;
    assert!((ratio - expected).abs() < 0.01, "{ratio} != {expected}");
    Ok(())
}

#[test]
fn toads_deal_damage_only_when_an_interval_spawns_them() -> Result<(), String> {
    let interval = base_mod("ToadSpawnInterval", "BASE", 250.0);
    let out = eval_skill(&spell("ChaosFrogExplosionPlayer", &[], &[interval]))?;
    assert!((num(&out, "HitTime")? - 0.25).abs() < 1e-9);
    assert!(num(&out, "AverageHit")? > 0.0);
    let inactive = eval_skill(&spell("ChaosFrogExplosionPlayer", &[], &[]))?;
    assert_eq!(num(&inactive, "AverageHit")?, 0.0);
    Ok(())
}

#[test]
fn skill_data_can_depend_on_the_stage() -> Result<(), String> {
    let mut radius = skill_data("radiusExtra", &json!(4.0));
    radius["tags"] = json!([{ "type": "Multiplier", "var": "SuperchargedSlamStage" }]);
    let mods = [skill_data("radius", &json!(20.0)), radius];
    let out = staged("SuperchargedSlamPlayer", "Supercharged Slam", 3.0, &mods)?;
    assert_eq!(num(&out, "AreaOfEffectRadius")?, 32.0);
    Ok(())
}

#[test]
fn mana_flare_consumes_full_mana_without_the_option() -> Result<(), String> {
    let mut fire = base_mod("FireMax", "BASE", 0.25);
    fire["tags"] =
        json!([{ "type": "PercentStat", "stat": "Mana", "percentVar": "CurrentManaPercentage" }]);
    let mods = [fire, skill_data("currentManaPercentage", &json!(true))];
    let out = eval_skill(&spell("ManaFlareTest", &[], &mods))?;
    let added = num(&out, "FireMaxBase")? - num(&out, "FireMinBase")?;
    assert!((added - 0.25 * num(&out, "Mana")?).abs() <= 1.0, "{added}");
    Ok(())
}
