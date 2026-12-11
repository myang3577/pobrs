//! Buffs on you: self-applied auras, non-buff skills, and global-effect off.

use pob_data_gen::game_data::GameDataBundle;
use serde_json::json;

use crate::{Gear, Node, Spec, TestResult, base_json, data};

use crate::calc::fixtures::{
    START_NODE, SkillSpec, add_skill, eval, eval_bundle, group, set_skill_data, with_skills,
};

const DETERMINATION: &str = "<Skill enabled=\"true\" slot=\"\"><Gem nameSpec=\"Determination\" \
    skillId=\"Determination\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>";

#[test]
fn self_applied_aura_counts_as_a_buff_on_you() -> TestResult {
    let bundle = data()?;
    let node = Node(
        2,
        "PerBuff",
        "notable",
        &["Regenerate 16 Life per second per Buff on you"],
    );
    let regen = |groups: &str| -> Result<f64, Box<dyn std::error::Error>> {
        let spec = Spec {
            nodes: &[2],
            groups,
            ..Spec::default()
        };
        let nodes = [START_NODE, Node(node.0, node.1, node.2, node.3)];
        Ok(eval_bundle(&spec, &nodes, &bundle)?.stat("LifeRegen"))
    };
    let plain = regen("")?;
    assert!((regen(DETERMINATION)? - (plain + 16.0)).abs() < 1e-6);
    Ok(())
}

fn buff_bundle() -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let buff = |id| SkillSpec {
        types: &["Buff", "Spell"],
        tags: json!([{"type": "GlobalEffect", "effectType": "Buff"}]),
        ..SkillSpec::spell(id, "buff_stat", [5.0, 5.0], "Evasion")
    };
    let mut bundle = with_skills(&[buff("RegularBuff"), buff("BloodRageLike")])?;
    set_skill_data(&mut bundle, "BloodRageLike", "thisIsNotABuff", &json!(true))?;
    Ok(bundle)
}

#[test]
fn buffs_of_skills_that_are_not_buffs_do_not_count_for_buff_on_you() -> TestResult {
    let bundle = buff_bundle()?;
    let node = Node(2, "PerBuff", "notable", &["+10 to Armour per Buff on you"]);
    let armour = |groups: &[&[&str]]| -> Result<f64, Box<dyn std::error::Error>> {
        let groups: String = groups.iter().map(|gems| group(gems)).collect();
        Ok(eval(
            &bundle,
            &groups,
            &[START_NODE, Node(node.0, node.1, node.2, node.3)],
            &[],
        )?
        .stat("Armour"))
    };
    let plain = armour(&[])?;
    assert_eq!(armour(&[&["RegularBuff"]])?, plain + 10.0);
    // The buff still applies; only its count differs.
    assert_eq!(armour(&[&["BloodRageLike"]])?, plain);
    assert_eq!(
        armour(&[&["RegularBuff"], &["BloodRageLike"]])?,
        plain + 10.0
    );
    Ok(())
}

#[test]
fn vaal_skill_without_global_effect_stays_active_when_global_is_off() -> TestResult {
    let mut bundle = data()?;
    let spec = SkillSpec {
        types: &["Spell", "Damage", "Vaal"],
        ..SkillSpec::spell("SoulSpell", "spell_min_fire", [100.0, 100.0], "FireMin")
    };
    add_skill(&mut bundle, &spec)?;
    let dps = |attributes: &str| -> Result<f64, Box<dyn std::error::Error>> {
        let groups = format!(
            r#"<Skill enabled="true" mainActiveSkill="1" slot=""><Gem nameSpec="SoulSpell" skillId="SoulSpell" level="1" quality="0" enabled="true" count="1" {attributes}/></Skill>"#
        );
        let spec = Spec {
            groups: &groups,
            ..Spec::default()
        };
        Ok(eval_bundle(&spec, &[START_NODE], &bundle)?.stat("TotalDPS"))
    };
    let enabled = dps(r#"enableGlobal1="true""#)?;
    assert!(enabled > 0.0);
    assert_eq!(dps(r#"enableGlobal1="false""#)?, enabled);
    Ok(())
}

#[test]
fn aura_conditioned_flask_recovery_applies_after_auras() -> TestResult {
    let mut bundle = data()?;
    let mut flask = base_json(
        "Test Life Flask",
        "Flask",
        &serde_json::Value::Null,
        &serde_json::Value::Null,
    );
    flask["flask"] = json!({
        "life": 100.0, "mana": 0.0, "duration": 4.0,
        "charges_used": 10.0, "charges_max": 20.0, "buff": []
    });
    bundle.bases.push(serde_json::from_value(flask)?);
    let node = Node(
        2,
        "FlaskWatcher",
        "notable",
        &[
            "Life Flask effects are not removed when Unreserved Life is Filled",
            "100% increased Life Recovery from Flasks while affected by Determination",
        ],
    );
    let gear = [Gear {
        slot: "Flask 1",
        text: "Rarity: NORMAL\nTest Life Flask".to_owned(),
    }];
    let nodes = [START_NODE, node];
    let base_spec = Spec {
        nodes: &[2],
        gear: &gear,
        ..Spec::default()
    };
    let without_aura = eval_bundle(&base_spec, &nodes, &bundle)?.stat("LifeRegenRecovery");
    let with_aura = eval_bundle(
        &Spec {
            groups: DETERMINATION,
            ..base_spec
        },
        &nodes,
        &bundle,
    )?
    .stat("LifeRegenRecovery");
    assert!(
        (with_aura - without_aura - 25.0).abs() < 1e-6,
        "{without_aura} -> {with_aura}"
    );
    Ok(())
}

#[test]
fn a_line_adds_to_the_buff_of_a_skill() -> TestResult {
    let mut bundle = buff_bundle()?;
    for skill in bundle.skills.iter_mut().filter(|s| s.id == "RegularBuff") {
        "Blood Rage".clone_into(&mut skill.name);
    }
    for gem in bundle.gems.iter_mut().filter(|g| g.name == "RegularBuff") {
        "Blood Rage".clone_into(&mut gem.name);
    }
    let groups =
        group(&["RegularBuff"]).replace("nameSpec=\"RegularBuff\"", "nameSpec=\"Blood Rage\"");
    let evasion = |lines: &'static [&'static str]| -> Result<f64, Box<dyn std::error::Error>> {
        let spec = Spec {
            nodes: &[2],
            groups: &groups,
            ..Spec::default()
        };
        Ok(eval_bundle(
            &spec,
            &[START_NODE, Node(2, "Rage", "notable", lines)],
            &bundle,
        )?
        .stat("Evasion"))
    };
    let raised = evasion(&["Blood Rage grants +10 to Evasion"])?;
    assert!(raised > evasion(&[])?);
    // The buff has 15 Evasion, like a buff of 5 with 10 from a passive.
    assert_eq!(raised, evasion(&["+10 to Evasion"])?);
    Ok(())
}
