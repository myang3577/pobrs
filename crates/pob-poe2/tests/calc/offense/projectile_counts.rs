//! Chains of skills, and damage that depends on what the projectiles of a skill did.

use serde_json::json;

use crate::common::builders::num;
use crate::common::{eval_simple, fire_spell, gem_slot};

#[test]
fn the_number_of_pierced_enemies_scales_the_damage_up_to_the_pierce_count() -> Result<(), String> {
    let damage = |pierced: u32| {
        let mut skill = fire_spell("PierceSpell", 100.0, 100.0);
        skill["stat_sets"][0]["base_flags"] = json!(["spell", "projectile", "hit"]);
        skill["skill_types"] = json!(["Spell", "Damage", "Projectile", "Fire"]);
        let out = eval_simple(
            &json!([skill]),
            &gem_slot("PierceSpell", false),
            &format!(
                r#"<Input name="skillPierceCount" number="{pierced}"/>
                <Input name="customMods" string="Projectiles pierce 2 targets
Projectiles deal 100% increased damage with hits and ailments for each enemy pierced"/>"#
            ),
        )?;
        num(&out, "AverageDamage")
    };
    let base = damage(0)?;
    assert!((damage(1)? / base - 2.0).abs() < 1e-9);
    assert!((damage(5)? / base - 3.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn only_the_flags_of_a_stat_set_let_a_skill_chain() -> Result<(), String> {
    let chain_max = |flags: &[&str]| -> Result<Option<f64>, String> {
        let mut skill = fire_spell("ChainSpell", 100.0, 100.0);
        skill["stat_sets"][0]["base_flags"] = json!(flags);
        skill["skill_types"] = json!(["Spell", "Damage", "Chains"]);
        let out = eval_simple(&json!([skill]), &gem_slot("ChainSpell", false), "")?;
        Ok(out.number("ChainMax"))
    };
    assert_eq!(chain_max(&["spell", "hit"])?, None);
    assert_eq!(chain_max(&["spell", "hit", "chaining"])?, Some(0.0));
    Ok(())
}

#[test]
fn fixed_projectile_count_keeps_extra_base_projectiles_and_ignores_other_modifiers()
-> Result<(), String> {
    let mut skill = fire_spell("FixedProjSpell", 100.0, 100.0);
    skill["stat_sets"][0]["base_flags"] = json!(["spell", "projectile", "hit"]);
    skill["skill_types"] = json!(["Spell", "Damage", "Projectile", "Fire"]);
    let flag = |name: &str| {
        json!({ "name": name, "mod_type": "FLAG", "value": true,
                "flags": 0, "keyword_flags": 0, "tags": [] })
    };
    let data = |key: &str, value: serde_json::Value| {
        json!({ "name": "SkillData", "mod_type": "LIST", "value": { "key": key, "value": value },
                "flags": 0, "keyword_flags": 0, "tags": [] })
    };
    skill["stat_sets"][0]["base_mods"] = json!([
        flag("NoAdditionalProjectiles"),
        data("fixedProjectileCount", json!(true)),
        data("extraBaseProjectiles", json!(4.0)),
    ]);
    let out = eval_simple(
        &json!([skill]),
        &gem_slot("FixedProjSpell", false),
        r#"<Input name="customMods" string="Skills fire 3 additional Projectiles"/>"#,
    )?;
    assert_eq!(num(&out, "ProjectileCount")?, 5.0);

    // Without fixedProjectileCount, NoAdditionalProjectiles stays at 1.
    skill["stat_sets"][0]["base_mods"] = json!([
        flag("NoAdditionalProjectiles"),
        data("extraBaseProjectiles", json!(4.0)),
    ]);
    let out = eval_simple(&json!([skill]), &gem_slot("FixedProjSpell", false), "")?;
    assert_eq!(num(&out, "ProjectileCount")?, 1.0);
    Ok(())
}
