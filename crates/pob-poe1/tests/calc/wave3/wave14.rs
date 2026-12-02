//! Support-triggered skills: the Automation support gives `TriggerRateCap`, `SkillTriggerRate`,
//! and `Speed` from the cooldowns of the trigger and the triggered skill.

use super::buffs::{SkillSpec, add_skill, eval_bundle, eval_groups};
use crate::{Node, START, Spec, TestResult};

const TICK: f64 = 0.033;

/// Rounds up to server ticks like the upstream `m_ceil(x * tickRate) / tickRate`.
fn ticks(seconds: f64) -> f64 {
    (seconds / TICK - 1e-9).ceil() * TICK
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
    let mut bundle = crate::data()?;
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

#[test]
fn life_cost_scales_added_chaos_damage_when_affordable() -> TestResult {
    let mut bundle = crate::data()?;
    let spell = SkillSpec::spell("PlainSpell", "spell_min_fire", [100.0, 100.0], "FireMin");
    add_skill(&mut bundle, &spell)?;
    let group = r#"<Skill enabled="true" mainActiveSkill="1" slot=""><Gem nameSpec="PlainSpell" skillId="PlainSpell" level="1" quality="0" enabled="true" count="1"/></Skill>"#;
    let notable = Node(
        2,
        "Witchmark",
        "notable",
        &[
            "Spells Cost +10% of Life",
            "Skills gain added Chaos Damage equal to 50% of Life Cost, if Life Cost is not higher than the maximum you could spend",
        ],
    );
    let spec = Spec {
        nodes: &[2],
        groups: group,
        ..Spec::default()
    };
    let out = eval_bundle(
        &spec,
        &[Node(START, "Marauder", "class_start", &[]), notable],
        &bundle,
        true,
    )?;
    let life = out.stat("Life");
    let cost = (life * 0.1).floor();
    assert!(
        (out.stat("LifeCost") - cost).abs() < 1e-9,
        "{}",
        out.stat("LifeCost")
    );
    assert!((out.stat("ChaosMinBase") - (cost * 0.5).floor()).abs() < 1e-9);
    assert!((out.stat("ChaosMaxBase") - (cost * 0.5).floor()).abs() < 1e-9);
    Ok(())
}
