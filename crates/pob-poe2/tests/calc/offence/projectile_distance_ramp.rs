//! Projectile damage that ramps with the distance to the enemy.

use serde_json::json;

use crate::common::builders::num;
use crate::common::{eval_build, fire_spell, gem_slot};

const POINT_BLANK: &str = r#"<CustomModifierBlock title="T" enabled="true">Projectiles deal 20% more Hit damage to targets in the first 3.5 metres of their movement, scaling down with distance travelled to reach 0% after 7 metres</CustomModifierBlock>"#;

fn average_damage(config: &str) -> Result<f64, String> {
    let mut skill = fire_spell("RampSpell", 100.0, 100.0);
    skill["stat_sets"][0]["base_flags"] = json!(["spell", "projectile", "hit"]);
    let out = eval_build(
        &json!([skill]),
        &json!([]),
        "",
        &gem_slot("RampSpell", false),
        config,
    )?;
    num(&out, "AverageDamage")
}

#[test]
fn point_blank_applies_at_the_default_enemy_distance() -> Result<(), String> {
    let base = average_damage("")?;
    let ramped = average_damage(POINT_BLANK)?;
    assert!((ramped / base - 1.2).abs() < 1e-9, "{ramped} / {base}");
    Ok(())
}

#[test]
fn point_blank_does_not_apply_beyond_the_ramp() -> Result<(), String> {
    let far = r#"<Input name="enemyDistance" number="100"/>"#;
    let base = average_damage(far)?;
    let ramped = average_damage(&format!("{far}{POINT_BLANK}"))?;
    assert!((ramped - base).abs() < 1e-9, "{ramped} vs {base}");
    Ok(())
}
