//! Damage against an enemy with Withered, Critical Weakness, or Fully Broken Armour.

use pob_poe2::calc::CalcOutput;
use serde_json::{Value, json};

use crate::common::builders::num;
use crate::common::{eval_simple, gem_slot, skill_def};

const ENEMY: &str =
    r#"<Input name="enemyIsBoss" string="None"/><Input name="enemyArmour" number="0"/>"#;

fn eval(skill: &Value, config: &str) -> Result<CalcOutput, String> {
    eval_simple(
        &json!([skill]),
        &gem_slot("Test", false),
        &format!("{ENEMY}{config}"),
    )
}

fn input(name: &str, value: f64) -> String {
    format!(r#"<Input name="{name}" number="{value}"/>"#)
}

#[test]
fn withered_increases_damage_over_time_of_all_types_but_not_hits() -> Result<(), String> {
    let dot = skill_def(
        "Test",
        Some(1.0),
        &["Spell", "Fire", "DamageOverTime"],
        &["spell"],
        &json!([{ "key": "fire_dot", "value": 100.0 }]),
    );
    let mut withering = dot.clone();
    withering["stat_sets"][0]["base_mods"] = json!([{
        "name": "Condition:CanWither", "mod_type": "FLAG", "value": true, "flags": 0,
        "keyword_flags": 0, "tags": []
    }]);
    let total_of = |skill: &Value, stacks: f64| -> Result<f64, String> {
        let out = eval(skill, &input("multiplierWitheredStackCount", stacks))?;
        num(&out, "TotalDotInstance")
    };
    let total = |stacks: f64| total_of(&withering, stacks);
    let base = total(0.0)?;
    // Stacks without a skill that inflicts Withered have no effect.
    assert!((total_of(&dot, 15.0)? - base).abs() < 1e-9);
    assert!((total(1.0)? - base * 1.05).abs() < 1e-9);
    assert!((total(15.0)? - base * 1.5).abs() < 1e-9);

    let hit = crate::common::fire_spell("Test", 100.0, 100.0);
    let plain = num(&eval(&hit, "")?, "AverageHit")?;
    let withered = eval(&hit, &input("multiplierWitheredStackCount", 10.0))?;
    assert_eq!(num(&withered, "AverageHit")?, plain);
    Ok(())
}

#[test]
fn critical_weakness_adds_to_the_scaled_crit_chance() -> Result<(), String> {
    let mut hit = crate::common::fire_spell("Test", 100.0, 100.0);
    hit["levels"][0]["crit_chance"] = json!(7.0);
    let scale =
        r#"<Input name="customMods" string="200% increased Critical Hit Chance"/>"#.to_owned();
    let crit = |config: &str| -> Result<f64, String> {
        num(&eval(&hit, &format!("{scale}{config}"))?, "CritChance")
    };
    let weak = r#"<Input name="conditionEnemyCriticalWeakness" boolean="true"/>"#;
    let stacks = |n: f64| format!("{weak}{}", input("enemyCriticalWeaknessStacks", n));
    assert_eq!(crit("")?, 21.0);
    assert_eq!(crit(&stacks(0.0))?, 21.0);
    assert_eq!(crit(&stacks(1.0))?, 22.0);
    assert_eq!(crit(&stacks(20.0))?, 31.0);
    assert_eq!(crit(weak)?, 31.0);
    Ok(())
}

#[test]
fn fully_broken_armour_increases_physical_hit_damage_by_25_percent() -> Result<(), String> {
    let hit = skill_def(
        "Test",
        Some(1.0),
        &["Spell", "Damage"],
        &["spell", "hit"],
        &json!([{ "key": "min_phys", "value": 100.0 }, { "key": "max_phys", "value": 100.0 }]),
    );
    let plain = num(&eval(&hit, "")?, "AverageHit")?;
    let broken = eval(
        &hit,
        r#"<Input name="conditionEnemyArmourBroken" boolean="true"/>"#,
    )?;
    assert!((num(&broken, "AverageHit")? - plain * 1.25).abs() < 1e-9);
    Ok(())
}
