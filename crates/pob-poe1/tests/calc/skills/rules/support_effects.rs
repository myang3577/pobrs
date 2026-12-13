//! Effects of support gems that change how a skill is used.

use std::fmt::Write;

use pob_data_gen::game_data::GameDataBundle;
use serde_json::{Value, json};

use super::{CalcResult, base_mod, breakdown_lines, bundle_with, calculate, calculate_with};
use crate::TestResult;
use crate::calc::fixtures::{
    START_NODE, SkillSpec, add_skill, assert_close, eval_bundle, rusted_sword,
};
use crate::{Spec, data};

/// The test attack with the modifiers of a support.
fn attack_with(mods: &[Value]) -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    let strike = bundle
        .skills
        .iter_mut()
        .find(|skill| skill.id == "TestStrike")
        .ok_or("missing TestStrike")?;
    strike.base_mods = serde_json::from_value(json!(mods))?;
    Ok(bundle)
}

fn attack_stat(
    bundle: &GameDataBundle,
    stat: &str,
    config: &[&str],
) -> Result<f64, Box<dyn std::error::Error>> {
    let gear = rusted_sword();
    let spec = Spec {
        gear: &gear,
        skill: true,
        config,
        ..Spec::default()
    };
    Ok(eval_bundle(&spec, &[START_NODE], bundle)?.stat(stat))
}

#[test]
fn one_of_three_hits_is_a_ruthless_blow() -> TestResult {
    let bundle = attack_with(&[
        base_mod("RuthlessBlowMaxCount", "BASE", &json!(3)),
        base_mod("RuthlessBlowHitMultiplier", "BASE", &json!(100)),
    ])?;
    let plain = attack_stat(&data()?, "TotalDPS", &[])?;
    let average = attack_stat(&bundle, "TotalDPS", &[])?;
    assert!((average / plain - 1.33).abs() < 1e-6);
    // The config can show only the ruthless blows, which are a third of the hits.
    let maximum = [r#"<Input name="ruthlessSupportMode" string="MAX"/>"#];
    let only = attack_stat(&bundle, "TotalDPS", &maximum)?;
    assert!((only / plain - 2.0 / 3.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn momentum_uses_the_average_stacks_unless_the_config_has_a_number() -> TestResult {
    let mut speed = base_mod("Speed", "INC", &json!(5));
    speed["tags"] = json!([{ "type": "Multiplier", "var": "MomentumStacks" }]);
    let bundle = attack_with(&[
        base_mod("SupportedByMomentum", "FLAG", &json!(true)),
        base_mod("MomentumStacksMax", "BASE", &json!(9)),
        base_mod("MomentumStacksExtra", "BASE", &json!(1)),
        speed,
    ])?;
    // (9 + 1) / 2 stacks give 25% increased speed.
    assert_close(attack_stat(&bundle, "Speed", &[])?, 1.5 * 1.25);
    let stacks = [r#"<Input name="MomentumStacks" number="2"/>"#];
    assert_close(attack_stat(&bundle, "Speed", &stacks)?, 1.5 * 1.1);
    Ok(())
}

/// A spell with 3 seals of Unleash, which it gains each 2 seconds, and the modifiers `mods`.
fn seal_spell(mods: &[Value]) -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    bundle_with("SealSpell", |skill| {
        skill["skill_types"] = json!(["Spell", "Damage", "CanRapidFire"]);
        let mut all = vec![
            base_mod("HasSeals", "FLAG", &json!(true)),
            base_mod("SealGainFrequency", "BASE", &json!(2)),
            base_mod("SealCount", "BASE", &json!(3)),
        ];
        all.extend_from_slice(mods);
        skill["base_mods"] = json!(all);
    })
}

#[test]
fn unleash_repeats_the_spell_with_its_seals() -> TestResult {
    let bundle = seal_spell(&[base_mod("SealRepeatPenalty", "MORE", &json!(-50))])?;
    let out = calculate(&bundle, "SealSpell", 1)?;
    assert_eq!(out.stat("AverageBurstHits"), 3.0);
    assert_close(out.stat("TimeMaxSeals"), 6.0);
    assert_close(out.stat("AverageBurstDamage"), 10.0 + 2.0 * 5.0);
    assert_close(out.stat("TotalDPS"), 10.0 * (1.0 + 0.5 / 1.1 * 0.5));
    Ok(())
}

#[test]
fn the_last_repeat_can_have_double_damage_chance() -> TestResult {
    let bundle = bundle_with("EchoSpell", |skill| {
        skill["base_mods"] = json!([
            base_mod("RepeatCount", "BASE", &json!(1)),
            base_mod("RepeatFinalDoubleDamageChance", "BASE", &json!(20)),
        ]);
    })?;
    let out = calculate(&bundle, "EchoSpell", 1)?;
    assert_close(out.stat("DoubleDamageChance"), 10.0);
    Ok(())
}

#[test]
fn items_can_add_to_a_stat_of_a_skill() -> TestResult {
    let mut bundle = data()?;
    add_skill(
        &mut bundle,
        &SkillSpec::spell(
            "Arcane Cloak",
            "arcane_cloak_consume_%_of_mana",
            [100.0, 100.0],
            "FireMin",
        ),
    )?;
    let bundle = serde_json::from_value(serde_json::to_value(&bundle)?)?;
    let hit = |lines: &'static [&'static str]| -> Result<f64, Box<dyn std::error::Error>> {
        Ok(calculate_with(&bundle, "Arcane Cloak", 1, lines)?.stat("AverageHit"))
    };
    let more = hit(&["Arcane Cloak Spends an additional 50% of current Mana"])? / hit(&[])?;
    assert_close(more, 1.5);
    Ok(())
}

/// Evaluates the test attack with support gems.
fn supported(bundle: &GameDataBundle, gems: &[&str]) -> CalcResult {
    let mut xml = String::new();
    for id in gems {
        write!(
            xml,
            r#"<Gem nameSpec="{id}" skillId="{id}" level="1" quality="0" enabled="true" count="1"/>"#
        )?;
    }
    let spec = Spec {
        gear: &rusted_sword(),
        skill: true,
        gems: &xml,
        ..Spec::default()
    };
    eval_bundle(&spec, &[START_NODE], bundle)
}

#[test]
fn constriction_prevents_the_other_supports() -> TestResult {
    let mut bundle = data()?;
    add_skill(
        &mut bundle,
        &SkillSpec::support(
            "SupportConstriction",
            &[],
            "constrict",
            [1.0, 1.0],
            "Unused",
            "BASE",
        ),
    )?;
    let hit = |gems: &[&str]| supported(&bundle, gems).map(|out| out.stat("AverageHit"));
    assert!(hit(&["Brutality"])? > hit(&[])?);
    assert_close(hit(&["Brutality", "SupportConstriction"])?, hit(&[])?);
    Ok(())
}

#[test]
fn a_support_can_change_the_requirements_of_the_gem() -> TestResult {
    let mut bundle = data()?;
    add_skill(
        &mut bundle,
        &SkillSpec::support(
            "Taxes",
            &[],
            "taxes",
            [100.0, 100.0],
            "GlobalAttributeRequirements",
            "MORE",
        ),
    )?;
    for gem in &mut bundle.gems {
        if gem.name == "TestStrike" {
            gem.req_str = 100;
        }
    }
    for skill in &mut bundle.skills {
        if skill.id == "TestStrike" {
            skill.levels[0].level_requirement = 70;
        }
    }
    let required = |gems: &[&str]| supported(&bundle, gems).map(|out| out.stat("ReqStr"));
    let plain = required(&[])?;
    assert!(plain > 0.0);
    assert_close(required(&["Taxes"])?, plain * 2.0);
    Ok(())
}

#[test]
fn the_seal_gain_time_shows_the_gain_frequency_and_the_action_speed() -> TestResult {
    let bundle = seal_spell(&[])?;
    let lines = &[
        "Skills Supported by Unleash have 25% increased Seal gain frequency",
        "10% increased Action Speed",
    ];
    // `CalcOffence.lua:972-981`. Upstream shows Unleash on a spell with these lines as "0.71s
    // ^8(base gain frequency)", "x 1.25", "x 1.10", and "= 0.57s ^8per Seal". The total is the
    // seal cooldown, which the action speed does not change.
    assert_eq!(
        breakdown_lines(&bundle, "SealSpell", lines, "SealGainTime")?,
        Some(
            [
                "Gain frequency:",
                "2.00s ^8(base gain frequency)",
                "x 1.25 ^8(increased/reduced gain frequency)",
                "x 1.10 ^8(action speed modifier)",
                "= 1.60s ^8per Seal",
            ]
            .map(str::to_owned)
            .to_vec()
        )
    );
    Ok(())
}
