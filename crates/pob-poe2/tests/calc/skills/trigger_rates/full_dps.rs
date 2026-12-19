//! The trigger name of a triggered skill in Full DPS (`Calcs.lua:372,390`), which the saved file
//! writes as the `source` of a `FullDPSSkill` (`Build.lua:1211`).

use pob_poe2::calc::CalcOutput;
use serde_json::{Value, json};

use super::{DODGE_SUPPORT, eval_meta, eval_triggered};
use crate::common::builders::{eval_fixture, mod_json, tree_and_constants};
use crate::common::skill_def;

fn triggers(out: &CalcOutput) -> Vec<(&str, Option<&str>)> {
    out.full_dps_parts
        .iter()
        .filter(|part| !part.name.starts_with("Full ") && !part.name.starts_with("Best "))
        .map(|part| (part.name.as_str(), part.trigger.as_deref()))
        .collect()
}

#[test]
fn a_skill_in_a_meta_gem_has_the_meta_gem_as_its_trigger() -> Result<(), String> {
    // `metaGemTriggerHandler` sets `infoTrigger` to the name of the meta gem
    // (`CalcTriggers.lua:568`).
    let out = eval_meta(DODGE_SUPPORT, &["First"], "")?;
    assert_eq!(triggers(&out), [("First", Some("Meta"))]);
    Ok(())
}

#[test]
fn a_skill_that_triggers_itself_has_its_own_name_as_its_trigger() -> Result<(), String> {
    // `defaultTriggerHandler` sets `infoTrigger` to the name of the triggered skill
    // (`CalcTriggers.lua:729,934`).
    let id = "HollowResonancePlayer";
    let out = eval_triggered(id, Some(0.5), 10.0)?;
    assert_eq!(triggers(&out), [(id, Some(id))]);
    Ok(())
}

#[test]
fn a_skill_that_assumes_self_cast_has_no_trigger() -> Result<(), String> {
    // `assumeSelfCast` sets an empty `infoTrigger` (`CalcTriggers.lua:435`).
    let out = eval_meta("SupportMetaCastOnMinionDeathPlayer", &["First"], "")?;
    assert_eq!(triggers(&out), [("First", None)]);
    Ok(())
}

/// A build with the skill `name` with the stat of The Saviour, which upstream maps to
/// `skill("triggeredBySaviour", true, { type = "SkillType", skillType = SkillType.Attack })`.
fn eval_savior(name: &str, kind: &str) -> Result<CalcOutput, String> {
    let savior = "display_mirage_warriors_no_spirit_strikes";
    let data = json!({ "key": "triggeredBySaviour", "value": true });
    let attacks = json!([{ "type": "SkillType", "skillType": "Attack" }]);
    let (tree, constants) = tree_and_constants(&[(
        savior,
        json!([mod_json("SkillData", "LIST", &data, &attacks)]),
    )])?;
    let stats = json!([
        { "key": savior, "value": 1.0 },
        { "key": "min_fire", "value": 10.0 },
        { "key": "max_fire", "value": 10.0 }
    ]);
    let flag = kind.to_lowercase();
    let mut skill = skill_def(
        "Skill",
        Some(1.0),
        &[kind, "Damage"],
        &[&flag, "hit"],
        &stats,
    );
    skill["name"] = Value::from(name);
    let xml = r#"<Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true"><Gem nameSpec="Skill" skillId="Skill" level="1" enabled="true"/></Skill>"#;
    let (skills, none) = (json!([skill]), json!([]));
    eval_fixture(&tree, &constants, (&none, &none, &skills), "", xml, "")
}

/// The trigger names of [`eval_savior`].
fn savior_triggers(name: &str, kind: &str) -> Result<Vec<Option<String>>, String> {
    Ok(triggers(&eval_savior(name, kind)?)
        .into_iter()
        .map(|(_, trigger)| trigger.map(str::to_owned))
        .collect())
}

#[test]
fn the_savior_triggers_attacks_and_reflection() -> Result<(), String> {
    // Upstream sets `infoTrigger` to "Saviour" for Reflection and for a skill with
    // `skillData.triggeredBySaviour` (`CalcPerform.lua:1493-1497`).
    let savior = [Some("Saviour".to_owned())];
    assert_eq!(savior_triggers("Strike", "Attack")?, savior);
    assert_eq!(savior_triggers("Bolt", "Spell")?, [None]);
    assert_eq!(savior_triggers("Reflection", "Spell")?, savior);
    Ok(())
}

#[test]
fn the_main_skill_tells_that_the_savior_triggers_it() -> Result<(), String> {
    // `CalcPerform.lua:1647`.
    let message = |name: &str, kind: &str| -> Result<Option<String>, String> {
        Ok(eval_savior(name, kind)?.skill.info_message)
    };
    let savior = Some("Triggered by a Crit from The Saviour".to_owned());
    assert_eq!(message("Strike", "Attack")?, savior);
    assert_eq!(message("Reflection", "Spell")?, savior);
    assert_eq!(message("Bolt", "Spell")?, None);
    Ok(())
}
