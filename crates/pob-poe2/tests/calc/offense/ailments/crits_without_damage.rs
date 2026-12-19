//! Ailment outputs of a skill that always crits when critical hits deal no damage: upstream sets
//! the chances before it checks the damage (`CalcOffence.lua:5463`).

use pob_poe2::calc::CalcOutput;
use serde_json::json;

use crate::common::builders::num;
use crate::common::{eval_simple, gem_slot, skill_def};

/// Every hit crits and deals no damage. The ailment threshold of the fixtures is 100.
const CRITS_WITHOUT_DAMAGE: &str = r#"<Input name="enemyFireResist" number="0"/><Input name="enemyColdResist" number="0"/><Input name="enemyLightningResist" number="0"/><Input name="customMods" string="Critical Hits deal no Damage&#10;+100% to Critical Hit Chance"/>"#;

fn cast(element: &str) -> Result<CalcOutput, String> {
    let skill = skill_def(
        "Nova",
        Some(1.0),
        &["Spell", "Damage"],
        &["spell", "hit"],
        &json!([
            { "key": format!("min_{element}"), "value": 1000.0 },
            { "key": format!("max_{element}"), "value": 1000.0 }
        ]),
    );
    eval_simple(
        &json!([skill]),
        &gem_slot("Nova", false),
        CRITS_WITHOUT_DAMAGE,
    )
}

#[test]
fn chill_chance_is_set_when_crits_deal_no_damage() -> Result<(), String> {
    let out = cast("cold")?;
    assert_eq!(num(&out, "CritChance")?, 100.0);
    assert_eq!(num(&out, "AverageHit")?, 0.0);
    assert_eq!(num(&out, "ChillChance")?, 100.0);
    assert_eq!(out.number("ChillDuration"), None);
    Ok(())
}

#[test]
fn shock_chance_is_zero_when_only_non_critical_hits_can_shock() -> Result<(), String> {
    let out = cast("lightning")?;
    assert!(num(&out, "ShockChanceOnHit")? > 0.0);
    assert_eq!(num(&out, "ShockChanceOnCrit")?, 0.0);
    assert_eq!(num(&out, "ShockChance")?, 0.0);
    assert_eq!(out.number("ShockDuration"), None);
    Ok(())
}

#[test]
fn ignite_keeps_its_duration_and_stacks_without_a_chance() -> Result<(), String> {
    let out = cast("fire")?;
    assert_eq!(num(&out, "IgniteChanceOnCrit")?, 0.0);
    assert_eq!(num(&out, "IgniteChance")?, 0.0);
    assert_eq!(num(&out, "IgniteChancePerHit")?, 0.0);
    assert_eq!(num(&out, "IgniteDuration")?, 4.0);
    assert_eq!(num(&out, "IgniteStacksMax")?, 1.0);
    assert_eq!(num(&out, "IgniteRollAverage")?, 50.0);
    assert_eq!(num(&out, "IgniteStackPotential")?, 0.0);
    assert_eq!(out.number("IgniteDPS"), None);
    Ok(())
}
