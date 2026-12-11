//! Damage of hits that depends on a critical hit, on the enemy, or on the projectile speed.

use serde_json::{Value, json};

use super::{NO_BOSS, eval_skill};
use crate::common::builders::num;
use crate::common::{eval_build_with_data, fire_spell, map_entry, skill_def, skill_with_stat_map};
use crate::skills::minions::summoned::minion_data;

/// A fire spell with 100 damage and 10% critical hit chance.
fn crit_spell() -> Value {
    let mut skill = fire_spell("Bolt", 100.0, 100.0);
    skill["levels"][0]["crit_chance"] = json!(10.0);
    skill
}

const RESIST: &str = r#"<Input name="enemyFireResist" number="20"/>"#;

#[test]
fn hits_that_are_not_critical_can_deal_no_damage() -> Result<(), String> {
    let out = eval_skill(&crit_spell(), &["Non-Critical Hits deal no Damage"], RESIST)?;
    assert_eq!(num(&out, "FireHitAverage")?, 0.0);
    // 100 damage with a critical damage bonus of 100% and 20% resistance.
    assert_eq!(num(&out, "FireCritAverage")?, 160.0);
    assert_eq!(num(&out, "FireEffMult")?, 0.8);
    assert_eq!(num(&out, "AverageHit")?, 16.0);
    Ok(())
}

#[test]
fn critical_hits_can_deal_no_damage() -> Result<(), String> {
    let out = eval_skill(&crit_spell(), &["Critical Hits deal no Damage"], RESIST)?;
    assert_eq!(num(&out, "FireCritAverage")?, 0.0);
    assert_eq!(num(&out, "AverageHit")?, 72.0);
    Ok(())
}

#[test]
fn enemy_can_have_the_resistance_of_the_player() -> Result<(), String> {
    let spell = |stat_map: &Value| {
        skill_with_stat_map(
            "Spark",
            Some(1.0),
            &["Spell", "Damage", "Lightning"],
            &["spell", "hit"],
            &json!([{ "key": "min_lightning", "value": 100 }, { "key": "max_lightning", "value": 100 }]),
            stat_map,
        )
    };
    let line = "Enemies in your Presence have Lightning Resistance equal to yours";
    // A quest gives 10% and the final act takes 60%.
    let mods = [line, "+100% to Lightning Resistance"];
    let out = eval_skill(&spell(&json!({})), &mods, "")?;
    assert_eq!(num(&out, "LightningResist")?, 50.0);
    assert_eq!(num(&out, "AverageHit")?, 50.0);
    Ok(())
}

#[test]
fn minions_hit_the_enemy_with_the_resistance_of_the_player() -> Result<(), String> {
    let mut data = minion_data();
    let bite = skill_with_stat_map(
        "Bite",
        Some(1.0),
        &["Spell", "Damage", "Lightning"],
        &["spell", "hit"],
        &json!([{ "key": "min_lightning", "value": 100 }, { "key": "max_lightning", "value": 100 }]),
        &json!({}),
    );
    for skill in data["skills"].as_array_mut().ok_or("no skills")? {
        if skill["id"] == "Bite" {
            *skill = bite.clone();
        }
    }
    let group = r#"<Skill mainActiveSkill="1" enabled="true">
        <Gem nameSpec="SummonTest" skillId="SummonTest" level="1" enabled="true"/></Skill>"#;
    let hit = |lines: &[&str]| {
        let mods = lines.join("&#10;");
        let config = format!(r#"{NO_BOSS}<Input name="customMods" string="{mods}"/>"#);
        let out = eval_build_with_data(&data, "", group, &config)?;
        num(&out, "Minion.LightningHitAverage")
    };
    let resist = "+100% to Lightning Resistance";
    assert_eq!(hit(&[resist])?, 100.0);
    let equal = "Enemies in your Presence have Lightning Resistance equal to yours";
    assert_eq!(hit(&[resist, equal])?, 50.0);
    Ok(())
}

#[test]
fn projectile_speed_can_also_increase_projectile_damage() -> Result<(), String> {
    let flag = map_entry("ProjectileSpeedAppliesToProjectileDamage", "FLAG", None, 0);
    let spell = |constants: &Value| {
        skill_with_stat_map(
            "Orb",
            Some(1.0),
            &["Spell", "Damage", "Fire", "Projectile"],
            &["spell", "hit", "projectile"],
            constants,
            &json!({ "speed_applies": flag }),
        )
    };
    let damage = [("min_fire", 100), ("max_fire", 100)]
        .map(|(key, value)| json!({ "key": key, "value": value }));
    let mods = ["30% increased Projectile Speed"];
    let plain = eval_skill(&spell(&json!(damage)), &mods, "")?;
    assert_eq!(num(&plain, "AverageHit")?, 100.0);
    let mut constants = damage.to_vec();
    constants.push(json!({ "key": "speed_applies", "value": 1 }));
    let out = eval_skill(&spell(&json!(constants)), &mods, "")?;
    assert_eq!(num(&out, "AverageHit")?, 130.0);
    Ok(())
}

#[test]
fn only_a_skill_that_hits_has_a_hit_damage_multiplier() -> Result<(), String> {
    let hit = eval_skill(&crit_spell(), &[], "")?;
    assert_eq!(num(&hit, "allMult")?, 1.0);
    let none = eval_skill(&crit_spell(), &["Deal no Damage"], "")?;
    assert!(none.number("allMult").is_none());
    let curse = skill_def("Curse", Some(1.0), &["Spell"], &["spell"], &json!([]));
    assert!(eval_skill(&curse, &[], "")?.number("allMult").is_none());
    Ok(())
}

#[test]
fn ignited_enemy_is_also_burning() -> Result<(), String> {
    let mods = ["50% increased Damage with Hits against Burning Enemies"];
    let hit = |config: &str| num(&eval_skill(&crit_spell(), &mods, config)?, "FireHitAverage");
    assert_eq!(hit("")?, 100.0);
    assert_eq!(
        hit(r#"<Input name="conditionEnemyIgnited" boolean="true"/>"#)?,
        150.0
    );
    Ok(())
}

#[test]
fn knockback_on_hit_has_a_distance() -> Result<(), String> {
    let out = eval_skill(&crit_spell(), &["Knocks Enemies Back on Hit"], "")?;
    assert_eq!(num(&out, "KnockbackChance")?, 100.0);
    assert_eq!(num(&out, "KnockbackDistance")?, 4.0);
    Ok(())
}

#[test]
fn skills_that_modifiers_disable_deal_no_damage() -> Result<(), String> {
    let out = eval_skill(&crit_spell(), &["Your Spells are disabled"], "")?;
    assert_eq!(num(&out, "CombinedDPS")?, 0.0);
    assert_eq!(out.number("TotalDPS"), None);
    Ok(())
}
