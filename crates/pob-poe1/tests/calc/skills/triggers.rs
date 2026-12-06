//! Triggered skills: trigger rate, cooldowns, and automation.

use crate::{TestResult, data};

use crate::calc::fixtures::{
    SkillSpec, add_skill, assert_close, eval_groups, set_skill_data, spell_group, ticks,
};
use serde_json::json;

#[test]
fn second_granted_effect_is_the_second_active_skill() -> TestResult {
    let mut bundle = data()?;
    for (id, damage) in [("PrimaryHit", 100.0), ("SecondaryHit", 300.0)] {
        let spec = SkillSpec::spell(id, "spell_min_fire", [damage, damage], "FireMin");
        add_skill(&mut bundle, &spec)?;
    }
    let gem = bundle
        .gems
        .iter_mut()
        .find(|gem| gem.granted_effect_id == "PrimaryHit")
        .ok_or("missing gem")?;
    gem.secondary_granted_effect_id = Some("SecondaryHit".to_owned());
    let dps = |index| -> Result<f64, Box<dyn std::error::Error>> {
        let group = spell_group("PrimaryHit", index);
        Ok(eval_groups(&group, &bundle, true)?.stat("TotalDPS"))
    };
    let ratio = dps(2)? / dps(1)?;
    assert!((ratio - 3.0).abs() < 1e-6, "ratio {ratio}");
    Ok(())
}

/// Evaluates a spell with a 1 second cooldown as the main skill.
fn cooldown_spell_output(
    name: &'static str,
) -> Result<pob_poe1::calc::Poe1CalcOutput, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    let spec = SkillSpec::spell(name, "spell_min_fire", [100.0, 100.0], "FireMin");
    add_skill(&mut bundle, &spec)?;
    let skill = bundle
        .skills
        .iter_mut()
        .find(|skill| skill.id == name)
        .ok_or("missing skill")?;
    for level in &mut skill.levels {
        level.cooldown = Some(1.0);
    }
    if name == "Tempest Shield" {
        skill.cast_time = Some(0.0);
        set_skill_data(&mut bundle, name, "showAverage", &json!(true))?;
    }
    eval_groups(&spell_group(name, 1), &bundle, true)
}

#[test]
fn tempest_shield_uses_trigger_timing_and_dps() -> TestResult {
    let out = cooldown_spell_output("Tempest Shield")?;
    // A cooldown of 1 second rounds up to 31 server ticks of 0.033 seconds.
    let cooldown = 31.0 * 0.033;
    for (key, value) in [
        ("Cooldown", cooldown),
        ("TriggerTime", cooldown),
        ("Time", cooldown),
        ("TriggerRateCap", 1.0 / cooldown),
        ("EffectiveSourceRate", 1.0 / cooldown),
        ("SkillTriggerRate", 1.0 / cooldown),
        ("Speed", 1.0 / cooldown),
    ] {
        assert!(
            (out.stat(key) - value).abs() < 1e-9,
            "{key}: {}",
            out.stat(key)
        );
    }
    assert!(out.stat("AverageDamage") > 0.0);
    assert_close(out.stat("CombinedAvg"), out.stat("TotalDPS"));
    Ok(())
}

#[test]
fn automation_as_main_skill_is_never_triggered() -> TestResult {
    let out = cooldown_spell_output("Automation")?;
    // `skipEffectiveRate` sends the skill to the `SkillTriggerRate = 0` branch.
    let cooldown = 31.0 * 0.033;
    assert!((out.stat("TriggerRateCap") - 1.0 / cooldown).abs() < 1e-9);
    // The source rate is the cap even when the skill is never triggered (`CalcTriggers.lua:735`).
    assert!((out.stat("EffectiveSourceRate") - 1.0 / cooldown).abs() < 1e-9);
    assert_eq!(out.stat("SkillTriggerRate"), 0.0);
    assert_eq!(out.stat("Speed"), 0.0);
    Ok(())
}

fn set_cooldown(
    skill_id: &str,
    cooldown: f64,
    bundle: &mut pob_data_gen::game_data::GameDataBundle,
) -> TestResult {
    let skill = bundle
        .skills
        .iter_mut()
        .find(|skill| skill.id == skill_id)
        .ok_or("missing skill")?;
    for level in &mut skill.levels {
        level.cooldown = Some(cooldown);
    }
    Ok(())
}

/// A meta gem `Automation` with a 0.6 second cooldown that grants the trigger support, and a
/// spell with the given cooldown.
fn automation_bundle(
    spell_cooldown: f64,
    recovery: f64,
) -> Result<pob_data_gen::game_data::GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    for spec in [
        SkillSpec::spell("Automation", "spell_min_fire", [1.0, 1.0], "FireMin"),
        SkillSpec::spell("RecallSpell", "spell_min_fire", [100.0, 100.0], "FireMin"),
    ] {
        add_skill(&mut bundle, &spec)?;
    }
    let support = SkillSpec {
        add: &["Triggered"],
        ..SkillSpec::support(
            "SupportAutomation",
            &[],
            "cooldown_speed",
            [recovery, recovery],
            "CooldownRecovery",
            "INC",
        )
    };
    add_skill(&mut bundle, &support)?;
    let skill = bundle
        .skills
        .iter_mut()
        .find(|skill| skill.id == "SupportAutomation")
        .ok_or("missing support")?;
    "Automation".clone_into(&mut skill.name);
    let gem = bundle
        .gems
        .iter_mut()
        .find(|gem| gem.name == "Automation")
        .ok_or("missing gem")?;
    gem.secondary_granted_effect_id = Some("SupportAutomation".to_owned());
    set_cooldown("Automation", 0.6, &mut bundle)?;
    set_cooldown("RecallSpell", spell_cooldown, &mut bundle)?;
    Ok(bundle)
}

const GROUP: &str = r#"<Skill enabled="true" mainActiveSkill="2" slot=""><Gem nameSpec="Automation" skillId="Automation" level="1" quality="0" enabled="true" count="1"/><Gem nameSpec="RecallSpell" skillId="RecallSpell" level="1" quality="0" enabled="true" count="1"/></Skill>"#;

#[test]
fn automation_support_triggers_at_the_longer_cooldown() -> TestResult {
    let bundle = automation_bundle(4.0, 100.0)?;
    let out = eval_groups(GROUP, &bundle, true)?;
    // The support doubles cooldown recovery: 4 / 2 = 2 seconds against 0.6 / 2 = 0.3 seconds.
    let action = ticks(2.0);
    for (key, value) in [
        ("TriggerRateCap", 1.0 / action),
        ("EffectiveSourceRate", 1.0 / action),
        ("SkillTriggerRate", 1.0 / action),
        ("Speed", 1.0 / action),
        ("TriggerTime", action),
        ("Time", action),
    ] {
        assert!(
            (out.stat(key) - value).abs() < 1e-9,
            "{key}: {} != {value}",
            out.stat(key)
        );
    }
    Ok(())
}

#[test]
fn automation_trigger_cooldown_applies_when_the_spell_has_none() -> TestResult {
    let bundle = automation_bundle(0.1, 0.0)?;
    let out = eval_groups(GROUP, &bundle, true)?;
    let action = ticks(0.6);
    assert!((out.stat("SkillTriggerRate") - 1.0 / action).abs() < 1e-9);
    assert!(out.stat("TotalDPS") > 0.0);
    Ok(())
}
