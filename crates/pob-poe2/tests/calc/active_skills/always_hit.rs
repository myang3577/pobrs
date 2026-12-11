//! Attacks that the enemy cannot evade (`skillData.cannotBeEvaded`).

use crate::common::builders::num;
use crate::common::{eval_build, gem_slot, skill_def};
use serde_json::{Value, json};

fn hit_chance(base_mods: &[Value]) -> Result<f64, String> {
    let mut skill = skill_def(
        "AttackTest",
        Some(1.0),
        &["Attack", "Melee"],
        &["attack", "melee"],
        &json!([]),
    );
    skill["stat_sets"][0]["base_mods"] = json!(base_mods);
    let out = eval_build(
        &json!([skill]),
        &json!([]),
        "",
        &gem_slot("AttackTest", false),
        r#"<Input name="enemyEvasion" number="5000"/>"#,
    )?;
    assert_eq!(num(&out, "HitChance")?, num(&out, "AccuracyHitChance")?);
    num(&out, "AccuracyHitChance")
}

#[test]
fn skill_that_cannot_be_evaded_always_hits() -> Result<(), String> {
    assert!(hit_chance(&[])? < 50.0);
    let always_hits = super::skill_data("cannotBeEvaded", &json!(true));
    assert_eq!(hit_chance(&[always_hits])?, 100.0);
    Ok(())
}
