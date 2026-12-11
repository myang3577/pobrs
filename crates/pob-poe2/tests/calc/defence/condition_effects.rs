//! Effects of conditions on the player and the enemy (`CalcSetup.lua`, `calcs.initModDB`).

use crate::common::builders::num;
use crate::common::{eval_build, eval_simple, fire_spell, gem_slot};
use pob_poe2::calc::CalcOutput;
use serde_json::json;

/// Calculates a build without skills and items.
pub(super) fn eval(config: &str) -> Result<CalcOutput, String> {
    eval_build(&json!([]), &json!([]), "", "", config)
}

fn check(option: &str) -> String {
    format!(r#"<Input name="{option}" boolean="true"/>"#)
}

#[test]
fn a_debilitated_or_intimidated_enemy_deals_less_damage() -> Result<(), String> {
    for option in ["conditionEnemyDebilitated", "conditionEnemyIntimidated"] {
        let out = eval(&check(option))?;
        assert_eq!(num(&out, "PhysicalEnemyDamageMult")?, 0.9, "{option}");
    }
    Ok(())
}

#[test]
fn an_intimidated_enemy_takes_more_damage() -> Result<(), String> {
    let skills = json!([fire_spell("TestSpell", 100.0, 100.0)]);
    let hit = |config: &str| {
        let out = eval_simple(&skills, &gem_slot("TestSpell", false), config)?;
        num(&out, "AverageHit")
    };
    let intimidated = hit(&check("conditionEnemyIntimidated"))?;
    assert!((intimidated / hit("")? - 1.1).abs() < 1e-9, "{intimidated}");
    Ok(())
}

#[test]
fn blind_lowers_the_accuracy_and_evasion_of_the_player() -> Result<(), String> {
    let evasion = r#"<Input name="customMods" string="+1000 to Evasion Rating"/>"#;
    let plain = num(&eval(evasion)?, "Evasion")?;
    let blind = eval(&format!("{evasion}{}", check("conditionBlinded")))?;
    assert_eq!(num(&blind, "Evasion")?, (plain * 0.8).round());
    Ok(())
}

#[test]
fn a_level_below_the_one_of_the_boss_does_not_lower_its_damage() -> Result<(), String> {
    let low = eval(r#"<Input name="enemyLevel" number="5"/>"#)?;
    let damage = "PhysicalEnemyDamage";
    assert_eq!(num(&low, damage)?, num(&eval("")?, damage)?);
    Ok(())
}
