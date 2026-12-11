//! Warcries: cast time, and the attacks that they exert (`CalcOffence.lua:2646-2920`).

use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::Poe1CalcOutput;
use serde_json::{Value, json};

use crate::calc::fixtures::{
    START_NODE, SkillSpec, add_skill, assert_close, bundle_with_types, gem, run_with_mods, ticks,
};
use crate::{Gear, Spec, TestResult, item};

type CalcResult = Result<Poe1CalcOutput, Box<dyn std::error::Error>>;

const COOLDOWN: f64 = 8.0;
const CAST_TIME: f64 = 0.8;
const ALLIES: &str = r#"<Input name="multiplierNearbyAlly" number="3"/>"#;

/// Game data with a warcry that has the modifiers.
fn bundle_with_cry(
    name: &str,
    mods: &[(&str, f64)],
) -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle = bundle_with_types(&["Slam", "MeleeSingleTarget"])?;
    let spec = SkillSpec {
        types: &["Warcry"],
        ..SkillSpec::spell("TestCry", "unused_stat", [0.0, 0.0], "Unused")
    };
    add_skill(&mut bundle, &spec)?;
    let cry = bundle
        .skills
        .iter_mut()
        .find(|skill| skill.id == "TestCry")
        .ok_or("missing warcry")?;
    name.clone_into(&mut cry.name);
    for level in &mut cry.levels {
        level.cooldown = Some(COOLDOWN);
        level.stored_uses = Some(1);
    }
    for (mod_name, value) in mods {
        cry.base_mods.push(serde_json::from_value(json!({
            "name": mod_name, "mod_type": "BASE", "value": value, "flags": 0,
            "keyword_flags": 0, "tags": [],
        }))?);
    }
    Ok(bundle)
}

/// Calculates `TestStrike`, or the warcry when `main` is 2, with player modifiers.
fn evaluate(
    bundle: GameDataBundle,
    main: u32,
    mods: &[(&str, &str, Value)],
    config: &[&str],
) -> CalcResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0"]),
    }];
    evaluate_with(bundle, &gear, main, mods, config)
}

fn evaluate_with(
    bundle: GameDataBundle,
    gear: &[Gear],
    main: u32,
    mods: &[(&str, &str, Value)],
    config: &[&str],
) -> CalcResult {
    let gems = [gem("TestStrike"), gem("TestCry")].concat();
    let groups =
        format!(r#"<Skill enabled="true" mainActiveSkill="{main}" slot="">{gems}</Skill>"#);
    let spec = Spec {
        gear,
        groups: &groups,
        config,
        ..Spec::default()
    };
    // Damage rounds to whole numbers, so the test uses a large hit.
    let hit = json!(1_000_000.0);
    let mut mods = mods.to_vec();
    mods.extend(["PhysicalMin", "PhysicalMax"].map(|name| (name, "BASE", hit.clone())));
    run_with_mods(bundle, &mods, &spec, &[START_NODE])
}

/// Uptime of a warcry that exerts `count` attacks of `TestStrike`, from 0 to 1.
fn uptime(out: &Poe1CalcOutput, count: f64) -> f64 {
    (count / out.stat("Speed") / (ticks(COOLDOWN) + CAST_TIME)).min(1.0)
}

#[test]
fn rallying_cry_exerts_attacks_with_damage_for_each_ally() -> TestResult {
    let mods = [
        ("RallyingExertedAttacks", 5.0),
        ("RallyingCryExertDamageBonus", 10.0),
    ];
    let plain = evaluate(bundle_with_cry("Other Cry", &[])?, 1, &[], &[ALLIES])?;
    let out = evaluate(bundle_with_cry("Rallying Cry", &mods)?, 1, &[], &[ALLIES])?;
    let uptime = uptime(&out, 5.0);
    assert!(uptime > 0.0 && uptime < 1.0);
    assert_close(out.stat("RallyingExertsCount"), 5.0);
    assert_close(out.stat("RallyingCryCastTime"), CAST_TIME);
    assert_close(out.stat("RallyingUpTimeRatio"), uptime * 100.0);
    // 3 allies give 30% more damage to the exerted attacks.
    let effect = 1.0 + 0.3 * uptime;
    assert_close(out.stat("OffensiveWarcryEffect"), effect);
    assert_close(out.stat("TotalDPS") / plain.stat("TotalDPS"), effect);
    Ok(())
}

#[test]
fn intimidating_cry_gives_exerted_attacks_double_damage() -> TestResult {
    let mods = [("IntimidatingExertedAttacks", 5.0)];
    let plain = evaluate(bundle_with_cry("Other Cry", &[])?, 1, &[], &[])?;
    let out = evaluate(bundle_with_cry("Intimidating Cry", &mods)?, 1, &[], &[])?;
    let uptime = uptime(&out, 5.0);
    assert_close(out.stat("MainHand.DoubleDamageChance"), uptime * 100.0);
    assert_close(out.stat("TotalDPS") / plain.stat("TotalDPS"), 1.0 + uptime);
    Ok(())
}

#[test]
fn exert_increases_scale_with_the_uptime() -> TestResult {
    let mods = [("AncestralExertedAttacks", 5.0)];
    let exerts = [("ExertAttackIncrease", "MORE", json!(40.0))];
    let plain = evaluate(bundle_with_cry("Ancestral Cry", &mods)?, 1, &[], &[])?;
    let out = evaluate(bundle_with_cry("Ancestral Cry", &mods)?, 1, &exerts, &[])?;
    let uptime = uptime(&out, 5.0);
    assert_close(out.stat("ExertedAttackAvgDmg"), 1.4);
    assert_close(
        out.stat("TotalDPS") / plain.stat("TotalDPS"),
        // A "more" modifier rounds to whole percent.
        1.0 + (40.0 * uptime).round() / 100.0,
    );
    Ok(())
}

#[test]
fn maximum_mode_exerts_every_attack() -> TestResult {
    let mods = [("AncestralExertedAttacks", 5.0)];
    let exerts = [("ExertAttackIncrease", "MORE", json!(40.0))];
    let config = [r#"<Input name="warcryMode" string="MAX"/>"#];
    let plain = evaluate(bundle_with_cry("Ancestral Cry", &mods)?, 1, &[], &config)?;
    let out = evaluate(
        bundle_with_cry("Ancestral Cry", &mods)?,
        1,
        &exerts,
        &config,
    )?;
    let ratio = out.stat("AverageDamage") / plain.stat("AverageDamage");
    assert_close(ratio, 1.4);
    Ok(())
}

#[test]
fn fist_of_war_boosts_slams_when_it_is_off_cooldown() -> TestResult {
    let boosts = [
        ("FistOfWarCooldown", "BASE", json!(2.0)),
        ("FistOfWarDamageMultiplier", "BASE", json!(50.0)),
    ];
    let plain = evaluate(bundle_with_cry("Other Cry", &[])?, 1, &[], &[])?;
    let out = evaluate(bundle_with_cry("Other Cry", &[])?, 1, &boosts, &[])?;
    // 1.5 attacks per second and a cooldown of 2 seconds: a third of the slams.
    assert_close(out.stat("FistOfWarUptimeRatio"), 100.0 / 3.0);
    assert_close(
        out.stat("TotalDPS") / plain.stat("TotalDPS"),
        1.0 + 0.5 / 3.0,
    );
    Ok(())
}

#[test]
fn warcry_speed_shortens_the_cast_time_of_a_warcry() -> TestResult {
    let out = evaluate(bundle_with_cry("Other Cry", &[])?, 2, &[], &[])?;
    assert_close(out.stat("WarcryCastTime"), CAST_TIME);
    let faster = [("WarcrySpeed", "INC", json!(60.0))];
    let out = evaluate(bundle_with_cry("Other Cry", &[])?, 2, &faster, &[])?;
    assert_close(out.stat("WarcryCastTime"), 0.5);
    Ok(())
}

#[test]
fn warcries_exert_attacks_with_a_shield() -> TestResult {
    let mut bundle = bundle_with_cry("Seismic Cry", &[("SeismicExertedAttacks", 5.0)])?;
    let strike = bundle
        .skills
        .iter_mut()
        .find(|skill| skill.id == "TestStrike")
        .ok_or("missing TestStrike")?;
    let flags = &mut strike.stat_sets[0].base_flags;
    flags.push("shieldAttack".to_owned());
    let gear = [Gear {
        slot: "Weapon 2",
        text: item("Buckler", &["Quality: 0"]),
    }];
    let out = evaluate_with(bundle, &gear, 1, &[], &[])?;
    assert_close(out.stat("SeismicExertsCount"), 5.0);
    assert_close(out.stat("SeismicUpTimeRatio"), uptime(&out, 5.0) * 100.0);
    assert_close(out.stat("OffensiveWarcryEffect"), 1.0);
    Ok(())
}

#[test]
fn only_the_main_hand_gets_the_damage_of_rallying_cry() -> TestResult {
    let mods = [
        ("RallyingExertedAttacks", 5.0),
        ("RallyingCryExertDamageBonus", 10.0),
    ];
    let dual = |cry: GameDataBundle| {
        let sword = || item("Rusted Sword", &["Quality: 0"]);
        let gear = ["Weapon 1", "Weapon 2"].map(|slot| Gear {
            slot,
            text: sword(),
        });
        evaluate_with(cry, &gear, 1, &[], &[ALLIES])
    };
    let plain = dual(bundle_with_cry("Other Cry", &[])?)?;
    let out = dual(bundle_with_cry("Rallying Cry", &mods)?)?;
    let effect = 1.0 + 0.3 * uptime(&out, 5.0);
    assert_close(out.stat("OffensiveWarcryEffect"), 1.0);
    assert_close(
        out.stat("AverageDamage") / plain.stat("AverageDamage"),
        f64::midpoint(effect, 1.0),
    );
    Ok(())
}
