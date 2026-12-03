//! Minion presence counts, presence exposure, life cost gating, and channelling thresholds.

use serde_json::{Value, json};

use crate::common::builders::{mod_json, num};
use crate::common::{eval_build, eval_simple, fire_spell, gem_slot, skill_with_stat_map};
use pob_poe2::calc::CalcOutput;

const NO_RESIST: &str =
    r#"<Input name="enemyIsBoss" string="None"/><Input name="enemyFireResist" number="0"/>"#;

fn custom(lines: &str) -> String {
    format!(r#"<Input name="customMods" string="{lines}"/>"#)
}

/// A mark that makes the enemy take 10% increased damage per minion in the presence of the
/// player, capped at 25% in total (`Predator's Mark`).
fn minion_mark() -> Value {
    let tags = json!([
        { "type": "Multiplier", "actor": "player", "var": "MinionPresenceCount",
          "limit": 25.0, "limitTotal": true },
        { "type": "GlobalEffect", "effectType": "Curse", "effectName": "MinionMark" }
    ]);
    let mapped = json!({
        "mods": [mod_json("DamageTaken", "INC", &json!(10.0), &tags)],
        "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
    });
    skill_with_stat_map(
        "MinionMark",
        Some(0.5),
        &["Spell", "Mark"],
        &["spell"],
        &json!([{ "key": "minion_mark", "value": 1.0 }]),
        &json!({ "minion_mark": mapped }),
    )
}

fn marked_hit(minions: u32) -> Result<f64, String> {
    let slots = format!(
        "{}{}",
        gem_slot("Bolt", false),
        gem_slot("MinionMark", true)
    );
    let config =
        format!(r#"{NO_RESIST}<Input name="multiplierMinionsInPresence" number="{minions}"/>"#);
    let out = eval_simple(
        &json!([fire_spell("Bolt", 100.0, 100.0), minion_mark()]),
        &slots,
        &config,
    )?;
    num(&out, "AverageHit")
}

#[test]
fn mark_scales_with_minions_in_presence_up_to_its_total_limit() -> Result<(), String> {
    let base = marked_hit(0)?;
    assert!((base - 100.0).abs() < 1e-6, "{base}");
    let two = marked_hit(2)?;
    assert!((two - 120.0).abs() < 1e-6, "{two} {}", marked_hit(3)?);
    // Three minions would give 30%, but the limit caps the total at 25%.
    assert!((marked_hit(3)? - 125.0).abs() < 1e-6);
    Ok(())
}

fn spell_hit(cost: &str, config: &str) -> Result<CalcOutput, String> {
    let mut skill = fire_spell("CostBolt", 100.0, 100.0);
    skill["levels"][0]["cost"] = json!({ cost: 20.0 });
    eval_build(
        &json!([skill]),
        &json!([]),
        "",
        &gem_slot("CostBolt", false),
        config,
    )
}

#[test]
fn presence_exposure_lowers_enemy_resistance() -> Result<(), String> {
    let resist =
        r#"<Input name="enemyIsBoss" string="None"/><Input name="enemyFireResist" number="50"/>"#;
    let plain = spell_hit("Mana", resist)?;
    let exposed = spell_hit(
        "Mana",
        &format!(
            "{resist}{}",
            custom("Enemies in your Presence have Fire Exposure")
        ),
    )?;
    assert!((num(&plain, "AverageHit")? - 50.0).abs() < 1e-6);
    // Exposure lowers the 50% resistance by 20%.
    assert!((num(&exposed, "AverageHit")? - 70.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn life_cost_gates_spell_damage_with_life_cost() -> Result<(), String> {
    let config = format!(
        "{NO_RESIST}{}",
        custom("50% increased Damage with Spells that cost Life")
    );
    let life = spell_hit("Life", &config)?;
    let mana = spell_hit("Mana", &config)?;
    assert!((num(&life, "AverageHit")? - 150.0).abs() < 1e-6);
    assert!((num(&mana, "AverageHit")? - 100.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn channelling_raises_stun_threshold() -> Result<(), String> {
    let line = custom("100% increased Stun Threshold while Channelling");
    let idle = eval_simple(&json!([]), "", &line)?;
    let channelling = eval_simple(
        &json!([]),
        "",
        &format!(r#"{line}<Input name="multiplierChannelling" number="1"/>"#),
    )?;
    let base = num(&idle, "StunThreshold")?;
    assert!((num(&channelling, "StunThreshold")? - 2.0 * base).abs() <= 1.0);
    Ok(())
}

/// A skill with a fire exposure chance and increased fire exposure effect (`SkillStatMap.lua`).
fn exposure_skill(chance: bool) -> Value {
    let plain = json!({
        "mods": [mod_json("FireExposureEffect", "INC", &Value::Null, &json!([]))],
        "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
    });
    let chance_map = json!({
        "mods": [mod_json("FireExposureChance", "BASE", &Value::Null, &json!([]))],
        "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
    });
    let mut stats = vec![
        json!({ "key": "min_fire", "value": 100.0 }),
        json!({ "key": "max_fire", "value": 100.0 }),
        json!({ "key": "fire_exposure_effect", "value": 50.0 }),
    ];
    let mut map = json!({ "fire_exposure_effect": plain });
    if chance {
        stats.push(json!({ "key": "fire_exposure_chance", "value": 100.0 }));
        map["fire_exposure_chance"] = chance_map;
    }
    skill_with_stat_map(
        "ExposureBolt",
        Some(1.0),
        &["Spell", "Damage", "Fire"],
        &["spell", "hit"],
        &json!(stats),
        &map,
    )
}

fn config_exposure_hit(chance: bool) -> Result<f64, String> {
    let config = format!(
        r#"{}<Input name="enemyFireResist" number="50"/><Input name="conditionEnemyFireExposure" boolean="true"/>"#,
        r#"<Input name="enemyIsBoss" string="None"/>"#
    );
    let out = eval_simple(
        &json!([exposure_skill(chance)]),
        &gem_slot("ExposureBolt", false),
        &config,
    )?;
    num(&out, "AverageHit")
}

#[test]
fn config_exposure_uses_the_exposure_effect_of_skills_that_can_apply_it() -> Result<(), String> {
    // The configured 20% exposure is not scaled when no skill can apply fire exposure.
    let plain = config_exposure_hit(false)?;
    assert!((plain - 70.0).abs() < 1e-6, "{plain}");
    // 50% increased exposure effect makes the exposure 30%, so 50% resistance becomes 20%.
    let scaled = config_exposure_hit(true)?;
    assert!((scaled - 80.0).abs() < 1e-6, "{scaled}");
    Ok(())
}
