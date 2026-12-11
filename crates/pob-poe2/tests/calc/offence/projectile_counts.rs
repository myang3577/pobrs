//! Damage that depends on what the projectiles of a skill did.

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
