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
    if id == "FlameblastPlayer" {
        skill["stat_sets"][0]["base_flags"] = json!(["spell", "hit", "channelRelease"]);
    }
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
    assert_eq!(num(&out, "HitTime")?, 10.0);
    let minimum = skill_data("minChannelTime", &json!(12.0));
    let out = staged("FlameblastPlayer", "Flameblast", 10.0, &[minimum])?;
    assert_eq!(num(&out, "ChannelTime")?, 12.0);
    assert_eq!(num(&out, "HitTime")?, 12.0);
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
    let more_speed = skill_data("flickerMoreSpeed", &json!(185.0));
    // Four strikes with 185% more Attack Speed after the first strike.
    let expected = 5.0 / (1.0 + 4.0 / 2.85);
    let ratio = speed(&[strikes, more_speed])? / single;
    assert!((ratio - expected).abs() < 0.01, "{ratio} != {expected}");
    Ok(())
}

#[test]
fn toads_deal_damage_only_when_an_interval_spawns_them() -> Result<(), String> {
    let interval = base_mod("ToadSpawnInterval", "BASE", 250.0);
    let out = eval_skill(&spell("ChaosFrogExplosionPlayer", &[], &[interval]))?;
    assert_eq!(out.number("HitTime"), None);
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

#[test]
fn blood_nova_consumes_full_unreserved_life_without_the_option() -> Result<(), String> {
    let mut phys = base_mod("PhysicalMin", "BASE", 0.25);
    phys["tags"] = json!([{
        "type": "PercentStat",
        "stat": "LifeUnreserved",
        "percentVar": "CurrentLifePercentage"
    }]);
    let mods = [phys, skill_data("currentLifePercentage", &json!(true))];
    let out = eval_skill(&spell("TriggeredBloodNovaPlayer", &[], &mods))?;
    let expected = (num(&out, "LifeUnreserved")? * 0.25).ceil();
    assert!((num(&out, "PhysicalMinBase")? - expected).abs() <= 1.0);
    Ok(())
}

#[test]
fn max_stages_can_scale_with_additional_projectiles() -> Result<(), String> {
    let mut bonus = base_mod("Damage", "MORE", 50.0);
    bonus["tags"] = json!([{ "type": "Multiplier", "var": "CrushingEarthStage" }]);
    let eval_with = |extra_proj: f64| -> Result<CalcOutput, String> {
        let mut skill = spell(
            "CrushingEarthPlayer",
            &["Channel"],
            &[
                base_mod("Multiplier:CrushingEarthMaxStages", "BASE", 2.0),
                base_mod("Multiplier:CrushingEarthMinimumStage", "BASE", 5.0),
                base_mod("MaxStagesPerAdditionalProjectile", "BASE", 2.0),
                base_mod("ProjectileCount", "BASE", extra_proj),
                bonus.clone(),
            ],
        );
        skill["name"] = json!("Crushing Earth");
        eval_skill(&skill)
    };
    let two_stages = eval_with(0.0)?;
    let six_stages = eval_with(2.0)?;
    // Stage caps at 2 without extra projectiles (1 + 2 * 0.5 = 2x), and at 6 with +2 projectiles
    // (1 + 6 * 0.5 = 4x).
    let ratio = num(&six_stages, "AverageHit")? / num(&two_stages, "AverageHit")?;
    assert!((ratio - 2.0).abs() < 1e-6, "{ratio}");
    Ok(())
}

#[test]
fn cyclone_sand_disk_and_perforate_drill_compute_hit_timing_and_burst() -> Result<(), String> {
    let cyclone = spell(
        "CyclonePlayer",
        &["Duration"],
        &[
            skill_data("duration", &json!(4.0)),
            skill_data("sandDiskSpawnInterval", &json!(0.5)),
            skill_data("sandDiskHitInterval", &json!(0.4)),
        ],
    );
    let out = eval_skill(&cyclone)?;
    let expected = 0.5 * 0.4 / num(&out, "Duration")?;
    assert!((num(&out, "HitTime")? - expected).abs() < 1e-9);

    let perforate = spell(
        "PerforatePlayer",
        &[],
        &[
            skill_data("perforateDrill", &json!(true)),
            skill_data("hitTimeOverride", &json!(0.2)),
        ],
    );
    let out = eval_skill(&perforate)?;
    assert_eq!(num(&out, "AverageBurstHits")?, 5.0);
    Ok(())
}

#[test]
fn eviscerate_and_infernal_step_average_burst_speed_and_damage() -> Result<(), String> {
    let eval_attack = |id: &str, mods: &[Value]| -> Result<CalcOutput, String> {
        let mut attack = skill_def(
            id,
            Some(1.0),
            &["Attack", "Melee"],
            &["attack", "melee", "hit"],
            &json!([]),
        );
        let mut all = vec![
            base_mod("FireMin", "BASE", 100.0),
            base_mod("FireMax", "BASE", 100.0),
        ];
        all.extend(mods.iter().cloned());
        attack["stat_sets"][0]["base_mods"] = json!(all);
        eval_skill(&attack)
    };
    let eviscerate_base = eval_attack("EvisceratePlayer", &[])?;
    let eviscerate = eval_attack(
        "EvisceratePlayer",
        &[
            base_mod("EviscerateStrikes", "BASE", 5.0),
            skill_data("flickersMoreSpeed", &json!(100.0)),
            skill_data("damagePerFlicker", &json!(20.0)),
        ],
    )?;
    assert_eq!(num(&eviscerate, "AverageBurstHits")?, 5.0);
    let expected_speed = 5.0 / (1.0 + 5.0 / 2.0);
    assert!(
        (num(&eviscerate, "Speed")? / num(&eviscerate_base, "Speed")? - expected_speed).abs()
            < 0.01
    );
    // (5 - 1) * 20 / 2 = 40% more damage.
    assert!(
        (num(&eviscerate, "AverageDamage")? / num(&eviscerate_base, "AverageDamage")? - 1.4).abs()
            < 0.01
    );

    let infernal_base = eval_attack(
        "InfernalStepPlayer",
        &[skill_data("baseFlickers", &json!(1.0))],
    )?;
    let infernal = eval_attack(
        "InfernalStepPlayer",
        &[
            skill_data("baseFlickers", &json!(2.0)),
            base_mod("AdditionalFlickersPerSacrificialFlame", "BASE", 2.0),
            skill_data("flickerMoreSpeed", &json!(100.0)),
        ],
    )?;
    assert_eq!(num(&infernal, "AverageBurstHits")?, 4.0);
    let expected_infernal = 4.0 / (1.0 + 3.0 / 2.0);
    assert!(
        (num(&infernal, "Speed")? / num(&infernal_base, "Speed")? - expected_infernal).abs() < 0.01
    );
    Ok(())
}
