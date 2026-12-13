//! Base modifiers of the stat sets of active and support gems.

use crate::common::builders::num;
use crate::common::{eval_build, fire_spell, gem_slot, skill_def};
use serde_json::{Value, json};

pub(crate) fn base_mod(name: &str, mod_type: &str, value: f64) -> Value {
    json!({ "name": name, "mod_type": mod_type, "value": value,
            "flags": 0, "keyword_flags": 0, "tags": [] })
}

fn with_base_mods(mut skill: Value, mods: &[Value]) -> Value {
    skill["stat_sets"][0]["base_mods"] = json!(mods);
    skill
}

fn support(id: &str, mods: &[Value]) -> Value {
    let mut skill = skill_def(id, None, &[], &[], &json!([]));
    skill["is_support"] = json!(true);
    with_base_mods(skill, mods)
}

fn average_hit(skills: &[Value], block: &str) -> Result<f64, String> {
    num(
        &eval_build(&json!(skills), &json!([]), "", block, "")?,
        "AverageHit",
    )
}

fn linked_group(active: &str, support: &str) -> String {
    format!(
        r#"<Skill mainActiveSkill="1" enabled="true">
        <Gem nameSpec="{active}" skillId="{active}" level="1" enabled="true"/>
        <Gem nameSpec="{support}" skillId="{support}" level="1" enabled="true"/></Skill>"#
    )
}

#[test]
fn active_stat_set_base_mods_are_applied() -> Result<(), String> {
    let plain = fire_spell("BaseModSpell", 100.0, 100.0);
    let boosted = with_base_mods(plain.clone(), &[base_mod("FireDamage", "INC", 50.0)]);
    let block = gem_slot("BaseModSpell", false);
    let before = average_hit(&[plain], &block)?;
    let after = average_hit(&[boosted], &block)?;
    assert!((after / before - 1.5).abs() < 1e-9, "{before} -> {after}");
    Ok(())
}

#[test]
fn support_stat_set_base_mods_are_applied() -> Result<(), String> {
    let spell = fire_spell("BaseModSpell", 100.0, 100.0);
    let plain = support("BaseModSupport", &[]);
    let boosted = support("BaseModSupport", &[base_mod("Damage", "MORE", 20.0)]);
    let block = linked_group("BaseModSpell", "BaseModSupport");
    let before = average_hit(&[spell.clone(), plain], &block)?;
    let after = average_hit(&[spell, boosted], &block)?;
    assert!((after / before - 1.2).abs() < 1e-9, "{before} -> {after}");
    Ok(())
}

#[test]
fn totem_support_base_mod_sets_the_totem_limit() -> Result<(), String> {
    let spell = fire_spell("BaseModSpell", 100.0, 100.0);
    let mut totem = support(
        "SupportMetaTotemSpellTotemPlayer",
        &[base_mod("ActiveTotemLimit", "OVERRIDE", 2.0)],
    );
    totem["add_skill_types"] = json!(["UsedByTotem"]);
    totem["add_flags"] = json!(["totem"]);
    let block = linked_group("BaseModSpell", "SupportMetaTotemSpellTotemPlayer");
    let out = eval_build(&json!([spell, totem]), &json!([]), "", &block, "")?;
    assert_eq!(num(&out, "ActiveTotemLimit")?, 2.0);
    Ok(())
}
