//! Minion presence counts, presence exposure, life cost gating, and channelling thresholds.

use serde_json::{Value, json};

use crate::common::builders::{mod_json, num};
use crate::common::{
    eval_build, eval_simple, fire_spell, gem_slot, skill_def, skill_with_stat_map,
};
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

#[test]
fn persistent_undead_minion_types_count_once_per_enabled_skill() -> Result<(), String> {
    let mut spell = fire_spell("Bolt", 100.0, 100.0);
    spell["stat_sets"][0]["base_mods"] = json!([mod_json(
        "Damage",
        "INC",
        &json!(10.0),
        &json!([{ "type": "Multiplier", "var": "PersistentUndeadMinionTypes" }])
    )]);
    let minion = |id, types: &[&str]| skill_def(id, Some(1.0), types, &["minion"], &json!([]));
    let undead = ["Minion", "Persistent", "CreatesUndeadMinion"];
    let skills = json!([
        spell,
        minion("Warrior", &undead),
        minion("Sniper", &undead),
        minion("Companion", &["Minion", "Persistent"]),
        minion("Unearth", &["Minion", "Duration", "CreatesUndeadMinion"])
    ]);
    let slots: String = [
        "Bolt",
        "Warrior",
        "Warrior",
        "Sniper",
        "Companion",
        "Unearth",
    ]
    .into_iter()
    .map(|id| gem_slot(id, false))
    .collect();
    let out = eval_simple(&skills, &slots, NO_RESIST)?;
    assert!((num(&out, "AverageHit")? - 120.0).abs() < 1e-9);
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

/// A disabled skill keeps its skill types, so a channelling skill that the equipment cannot use
/// still sets `Channelling`. Upstream: Parry without a buckler and Focused Channel raise the stun
/// threshold from 1580 to 2370 (`CalcPerform.lua:460`).
#[test]
fn disabled_channelling_skill_still_channels() -> Result<(), String> {
    let types = ["Attack", "Melee", "Channel", "RequiresShield"];
    let skill = skill_def(
        "ChannelTest",
        Some(1.0),
        &types,
        &["attack", "melee"],
        &json!([]),
    );
    let skills = json!([skill]);
    let gem = gem_slot("ChannelTest", false);
    let line = custom("50% increased Stun Threshold while Channelling");
    let idle = eval_build(&skills, &json!([]), "", &gem, "")?;
    let channelling = eval_build(&skills, &json!([]), "", &gem, &line)?;
    assert_eq!(num(&channelling, "CombinedDPS")?, 0.0);
    let base = num(&idle, "StunThreshold")?;
    assert!((num(&channelling, "StunThreshold")? - 1.5 * base).abs() <= 1.0);
    Ok(())
}

/// The main skill of the player sets `UsedMovementSkillRecently` when it is a movement skill
/// (`CalcPerform.lua:451`).
#[test]
fn movement_skill_is_used_recently() -> Result<(), String> {
    let line = custom("50% increased Stun Threshold if you've used a Movement Skill Recently");
    let threshold = |types: &[&str]| -> Result<f64, String> {
        let skill = skill_def("MoveTest", Some(1.0), types, &["spell"], &json!([]));
        let gem = gem_slot("MoveTest", false);
        num(
            &eval_build(&json!([skill]), &json!([]), "", &gem, &line)?,
            "StunThreshold",
        )
    };
    let still = threshold(&["Spell"])?;
    assert!((threshold(&["Spell", "Movement"])? - 1.5 * still).abs() <= 1.0);
    Ok(())
}

/// A skill with increased fire exposure effect and the modifier `source` (`SkillStatMap.lua`).
fn exposure_skill(source: &Value) -> Value {
    let entry = |modifier: &Value| {
        let unset = Value::Null;
        json!({
            "mods": [modifier], "groups": [], "div": unset, "mult": unset, "value": unset,
            "base": unset, "skill_flag": unset
        })
    };
    let effect = mod_json("FireExposureEffect", "INC", &Value::Null, &json!([]));
    skill_with_stat_map(
        "ExposureBolt",
        Some(1.0),
        &["Spell", "Damage", "Fire"],
        &["spell", "hit"],
        &json!([
            { "key": "fire_exposure_effect", "value": 50.0 },
            { "key": "exposure_source", "value": 100.0 },
            { "key": "min_fire", "value": 100.0 },
            { "key": "max_fire", "value": 100.0 }
        ]),
        &json!({ "fire_exposure_effect": entry(&effect), "exposure_source": entry(source) }),
    )
}

fn config_exposure_hit(source: &Value) -> Result<f64, String> {
    let config = format!(
        r#"{}<Input name="enemyFireResist" number="50"/><Input name="conditionEnemyFireExposure" boolean="true"/>"#,
        r#"<Input name="enemyIsBoss" string="None"/>"#
    );
    let out = eval_simple(
        &json!([exposure_skill(source)]),
        &gem_slot("ExposureBolt", false),
        &config,
    )?;
    num(&out, "AverageHit")
}

#[test]
fn config_exposure_uses_the_exposure_effect_of_skills_that_can_apply_it() -> Result<(), String> {
    // The configured exposure needs a skill that can apply it.
    let unrelated = mod_json("ColdExposureChance", "BASE", &Value::Null, &json!([]));
    let plain = config_exposure_hit(&unrelated)?;
    assert!((plain - 50.0).abs() < 1e-6, "{plain}");
    // 50% increased exposure effect makes the exposure 30%, so 50% resistance becomes 20%.
    let chance = mod_json("FireExposureChance", "BASE", &Value::Null, &json!([]));
    let scaled = config_exposure_hit(&chance)?;
    assert!((scaled - 80.0).abs() < 1e-6, "{scaled}");
    Ok(())
}

#[test]
fn config_exposure_ignores_the_conditions_of_the_skill_that_inflicts_it() -> Result<(), String> {
    for tags in [
        json!([{ "type": "Condition", "var": "CritInPast8Sec" }, { "type": "Condition", "var": "ColdHasDamage" }]),
        json!([{ "type": "ActorCondition", "actor": "enemy", "var": "Shocked" }]),
    ] {
        let flag = mod_json("InflictExposure", "FLAG", &json!(true), &tags);
        let hit = config_exposure_hit(&flag)?;
        assert!((hit - 80.0).abs() < 1e-6, "{tags}: {hit}");
    }
    Ok(())
}
