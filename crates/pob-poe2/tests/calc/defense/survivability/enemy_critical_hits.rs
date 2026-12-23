//! The critical hits of the enemy with the client constants.

use crate::common::builders::num;
use crate::common::client_constants::eval_with_constants;
use crate::common::{fire_spell, gem_slot};
use serde_json::json;

/// The monster `base_critical_hit_damage_bonus` gives the default critical damage bonus of the
/// enemy.
#[test]
fn enemy_critical_damage_bonus_follows_the_client() -> Result<(), String> {
    let crit_effect = |bonus: f64| -> Result<f64, String> {
        let out = eval_with_constants(
            &json!([fire_spell("TestSpell", 1.0, 1.0)]),
            (
                &gem_slot("TestSpell", false),
                r#"<Input name="enemyCritChance" number="100"/>"#,
            ),
            |constants| constants.monster.base_critical_hit_damage_bonus = bonus,
        )?;
        num(&out, "EnemyCritEffect")
    };
    // The share of hits that crit stays the same, so the extra damage doubles with the bonus.
    let (client, doubled) = (crit_effect(30.0)?, crit_effect(60.0)?);
    assert!(client > 1.0);
    assert!(((doubled - 1.0) - 2.0 * (client - 1.0)).abs() < 1e-9);
    Ok(())
}
