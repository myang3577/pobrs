//! Supports that give a cooldown and stored uses to the skill, such as Hourglass.

use crate::common::builders::num;
use crate::common::{eval_build, skill_def};
use pob_poe2::calc::CalcOutput;
use serde_json::{Value, json};

fn with_cooldown(mut skill: Value, cooldown: f64, uses: u32) -> Value {
    skill["levels"][0]["cooldown"] = json!(cooldown);
    skill["levels"][0]["stored_uses"] = json!(uses);
    skill
}

fn eval_supported(skill: &Value, uses: u32) -> Result<CalcOutput, String> {
    let mut support = skill_def("CooldownSupport", None, &[], &[], &json!([]));
    support["is_support"] = json!(true);
    let support = with_cooldown(support, 2.0, uses);
    let group = r#"<Skill mainActiveSkill="1" enabled="true">
        <Gem nameSpec="SpellTest" skillId="SpellTest" level="1" enabled="true"/>
        <Gem nameSpec="CooldownSupport" skillId="CooldownSupport" level="1" enabled="true"/></Skill>"#;
    eval_build(&json!([skill, support]), &json!([]), "", group, "")
}

#[test]
fn support_cooldown_limits_the_speed_of_a_skill_without_a_cooldown() -> Result<(), String> {
    let out = eval_supported(&super::spell("SpellTest", &[], &[]), 1)?;
    // Two seconds round up to 61 ticks of 0.033 seconds.
    assert!((num(&out, "Cooldown")? - 2.013).abs() < 1e-9);
    assert!((num(&out, "Speed")? - 1.0 / 2.013).abs() < 1e-9);
    // The cast rate does not include the cooldown.
    assert_eq!(num(&out, "CastRate")?, 1.0);
    assert_eq!(num(&out, "StoredUses")?, 1.0);
    Ok(())
}

#[test]
fn support_cooldown_adds_to_the_cooldown_of_the_skill() -> Result<(), String> {
    let spell = with_cooldown(super::spell("SpellTest", &[], &[]), 3.0, 4);
    let out = eval_supported(&spell, 1)?;
    // The stored uses of the skill replace the ones of the support, and more than one stored use
    // stops the rounding to server ticks.
    assert_eq!(num(&out, "StoredUses")?, 4.0);
    assert!((num(&out, "Cooldown")? - 5.0).abs() < 1e-9);
    Ok(())
}
