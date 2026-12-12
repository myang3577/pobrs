//! Action speed of the player and the enemy with the slows on them.

use crate::common::builders::num;
use crate::common::{eval_build, eval_build_with_gems, global_mod_skill};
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
fn an_item_curse_uses_the_skill_and_the_players_curse_effect() -> Result<(), String> {
    let name = "Temporal Chains";
    let curse = global_mod_skill(
        name,
        &["AppliesCurse", "Hex"],
        ("chains_slow", -40.0),
        ("TemporalChainsActionSpeed", "INC", None),
        ("Curse", name),
    );
    let gem = json!({
        "id": "G/TemporalChains", "name": name, "granted_effect_id": name,
        "is_support": false, "natural_max_level": 20, "req_str": 0, "req_dex": 0, "req_int": 0,
        "additional_granted_effect_ids": [], "secondary_granted_effect_id": null, "tags": []
    });
    for (effect, speed) in [
        ("", 0.6),
        ("&#10;Temporal Chains has 50% reduced Effect on you", 0.8),
        ("&#10;Unaffected by Temporal Chains", 1.0),
    ] {
        let config = format!(
            r#"<Input name="customMods" string="You are Cursed with Temporal Chains{effect}"/>"#
        );
        let out =
            eval_build_with_gems(&json!([curse]), &json!([gem]), &json!([]), "", "", &config)?;
        assert_eq!(out.number("ActionSpeedMod"), Some(speed), "{effect}");
    }
    Ok(())
}

#[test]
fn enemy_without_action_speed_has_an_infinite_survival_time() -> Result<(), String> {
    // Chill and freeze slows of 100% in total leave no action speed.
    let frozen = r#"<Input name="conditionEnemyFrozen" boolean="true"/>"#;
    let out = eval(&format!("{NO_BOSS}{CHILLED_ENEMY}{frozen}"))?;
    assert!(num(&out, "enemySkillTime").is_err());
    assert_eq!(num(&out, "EHPSurvivalTime")?, f64::INFINITY);
    assert!(num(&out, "TotalEHP")? > 0.0);
    Ok(())
}
