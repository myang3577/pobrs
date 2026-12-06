//! Enemy action speed from its own chill flag, on top of the chill debuff.

use crate::common::builders::num;
use crate::common::eval_build;
use serde_json::json;

fn enemy_skill_time(config: &str) -> Result<f64, String> {
    let out = eval_build(&json!([]), &json!([]), "", "", config)?;
    num(&out, "enemySkillTime")
}

#[test]
fn unchilled_enemy_uses_the_configured_enemy_speed() -> Result<(), String> {
    assert!((enemy_skill_time("")? - 0.7).abs() < 1e-9);
    Ok(())
}

#[test]
fn chilled_enemy_is_slowed_by_the_debuff_and_its_own_chill_flag() -> Result<(), String> {
    // Two 30% slows: 0.7 s / (1 - 0.3 - 0.3).
    let time = enemy_skill_time(r#"<Input name="conditionEnemyChilled" boolean="true"/>"#)?;
    assert!((time - 0.7 / 0.4).abs() < 1e-9, "time {time}");
    Ok(())
}

#[test]
fn enemy_without_action_speed_has_an_infinite_survival_time_that_is_not_stored()
-> Result<(), String> {
    // Chill and freeze slows of 130% in total leave no action speed. Infinite outputs are dropped.
    let config = r#"<Input name="conditionEnemyChilled" boolean="true"/><Input name="conditionEnemyFrozen" boolean="true"/>"#;
    let out = eval_build(&json!([]), &json!([]), "", "", config)?;
    assert!(num(&out, "enemySkillTime").is_err());
    assert!(num(&out, "EHPSurvivalTime").is_err());
    assert!(num(&out, "TotalEHP")? > 0.0);
    Ok(())
}
