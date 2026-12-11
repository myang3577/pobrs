//! Action speed of the player and the enemy with the slows on them.

use crate::common::builders::num;
use crate::common::eval_build;
use pob_poe2::calc::CalcOutput;
use serde_json::json;

const CHILLED_ENEMY: &str = r#"<Input name="conditionEnemyChilled" boolean="true"/>"#;
const NO_BOSS: &str = r#"<Input name="enemyIsBoss" string="None"/>"#;

fn eval(config: &str) -> Result<CalcOutput, String> {
    eval_build(&json!([]), &json!([]), "", "", config)
}

#[test]
fn unchilled_enemy_uses_the_configured_enemy_speed() -> Result<(), String> {
    assert!((num(&eval("")?, "enemySkillTime")? - 0.7).abs() < 1e-9);
    Ok(())
}

#[test]
fn chill_slows_the_enemy_once() -> Result<(), String> {
    let out = eval(&format!("{NO_BOSS}{CHILLED_ENEMY}"))?;
    assert_eq!(num(&out, "CurrentChill")?, 30.0);
    let time = num(&out, "enemySkillTime")?;
    assert!((time - 0.7 / 0.7).abs() < 1e-9, "time {time}");
    Ok(())
}

#[test]
fn unique_enemy_halves_the_slow_but_not_the_chill_magnitude() -> Result<(), String> {
    let out = eval(CHILLED_ENEMY)?;
    assert_eq!(num(&out, "CurrentChill")?, 30.0);
    let time = num(&out, "enemySkillTime")?;
    assert!((time - 0.7 / 0.85).abs() < 1e-9, "time {time}");
    Ok(())
}

#[test]
fn slowing_potency_of_debuffs_scales_the_chill_on_the_player() -> Result<(), String> {
    let chilled = r#"<Input name="conditionChilled" boolean="true"/>"#;
    assert!((num(&eval(chilled)?, "ActionSpeedMod")? - 0.7).abs() < 1e-9);
    let potency =
        r#"<Input name="customMods" string="50% reduced Slowing Potency of Debuffs on You"/>"#;
    let speed = num(&eval(&format!("{chilled}{potency}"))?, "ActionSpeedMod")?;
    assert!((speed - 0.85).abs() < 1e-9, "speed {speed}");
    Ok(())
}

#[test]
fn enemy_without_action_speed_has_an_infinite_survival_time_that_is_not_stored()
-> Result<(), String> {
    // Chill and freeze slows of 100% in total leave no action speed. Infinite outputs are dropped.
    let frozen = r#"<Input name="conditionEnemyFrozen" boolean="true"/>"#;
    let out = eval(&format!("{NO_BOSS}{CHILLED_ENEMY}{frozen}"))?;
    assert!(num(&out, "enemySkillTime").is_err());
    assert!(num(&out, "EHPSurvivalTime").is_err());
    assert!(num(&out, "TotalEHP")? > 0.0);
    Ok(())
}
