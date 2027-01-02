//! Ailment chances and magnitudes of the main skill.

use serde_json::{Value, json};

use super::{NO_BOSS, eval_skill};
use crate::common::builders::num;
use crate::common::{eval_build, fire_spell, gem_slot, skill_def};

fn physical_spell() -> Value {
    skill_def(
        "Spike",
        Some(1.0),
        &["Spell", "Damage", "Physical"],
        &["spell", "hit"],
        &json!([{ "key": "min_phys", "value": 100 }, { "key": "max_phys", "value": 100 }]),
    )
}

#[test]
fn shock_chance_without_lightning_damage_has_no_effect() -> Result<(), String> {
    let bolt = fire_spell("Bolt", 100.0, 100.0);
    let out = eval_skill(&bolt, &["40% chance to Shock"], "")?;
    assert_eq!(num(&out, "ShockChance")?, 40.0);
    assert_eq!(out.number("ShockDuration"), None);
    Ok(())
}

#[test]
fn an_ignited_character_is_burning() -> Result<(), String> {
    let bolt = fire_spell("Bolt", 1.0, 1.0);
    let mods = ["You always Ignite while Burning"];
    let ignited = r#"<Input name="conditionIgnited" boolean="true"/>"#;
    assert!(num(&eval_skill(&bolt, &mods, "")?, "IgniteChance")? < 100.0);
    assert_eq!(
        num(&eval_skill(&bolt, &mods, ignited)?, "IgniteChance")?,
        100.0
    );
    Ok(())
}

#[test]
fn aggravated_bleeding_deals_twice_the_damage() -> Result<(), String> {
    let mods = ["100% chance to inflict Bleeding on Hit"];
    let aggravated = r#"<Input name="conditionBleedAggravated" boolean="true"/>"#;
    let plain = num(&eval_skill(&physical_spell(), &mods, "")?, "BleedDPS")?;
    let out = eval_skill(&physical_spell(), &mods, aggravated)?;
    assert_eq!(num(&out, "BleedMagnitudeEffect")?, 2.0);
    assert!((num(&out, "BleedDPS")? - 2.0 * plain).abs() < 1e-9);
    Ok(())
}

#[test]
fn ailments_only_from_critical_hits_have_no_chance_on_other_hits() -> Result<(), String> {
    let mut spike = physical_spell();
    spike["levels"][0]["crit_chance"] = json!(10.0);
    let mode = r#"<Input name="ailmentMode" string="CRIT"/>"#;
    let out = eval_skill(&spike, &["50% chance to Poison on Hit"], mode)?;
    assert_eq!(num(&out, "PoisonChanceOnHit")?, 0.0);
    assert_eq!(num(&out, "PoisonChanceOnCrit")?, 50.0);
    Ok(())
}

#[test]
fn shock_from_blocks_needs_no_shocked_enemy() -> Result<(), String> {
    let line = "40% chance to Shock Attackers for 4 seconds on Block";
    let out = eval_skill(&fire_spell("Bolt", 100.0, 100.0), &[line], "")?;
    assert_eq!(num(&out, "CurrentShock")?, 20.0);
    Ok(())
}

#[test]
fn maximum_life_can_increase_the_magnitude_of_ailments_on_the_enemy() -> Result<(), String> {
    let chilled = r#"<Input name="conditionEnemyChilled" boolean="true"/>"#;
    let mods = [
        "+458 to maximum Life",
        "Non-Channelling Spells have 3% increased Magnitude of Ailments per 100 maximum Life",
    ];
    let out = eval_skill(&fire_spell("Bolt", 100.0, 100.0), &mods, chilled)?;
    let life = num(&out, "Life")?;
    assert!((500.0..600.0).contains(&life), "life {life}");
    // 30% Chill with 15% increased magnitude, rounded down.
    assert_eq!(num(&out, "CurrentChill")?, 34.0);
    Ok(())
}

#[test]
fn the_chill_of_a_party_member_is_not_the_chill_of_the_player() -> Result<(), String> {
    // What upstream exports for the enemy of a build that chills it by 30%.
    let party = r#"<Party destination="All" append="false" ShowAdvanceTools="false"><ImportedBuffs name="EnemyConditions">Condition:AlreadyChilled
Condition:Chilled</ImportedBuffs><ImportedBuffs name="EnemyMods">Multiplier:ChillEffect
30||Multiplier:ChillEffect|BASE|-|-|-</ImportedBuffs></Party>"#;
    let bolt = fire_spell("Bolt", 100.0, 100.0);
    let gems = gem_slot(bolt["id"].as_str().unwrap_or_default(), false);
    let skills = json!([bolt]);
    let out = eval_build(&skills, &json!([]), party, &gems, NO_BOSS)?;
    // Upstream: `CurrentChill` comes from the Chill of the player only (`CalcPerform.lua:3432`).
    assert_eq!(num(&out, "CurrentChill")?, 0.0);
    let chilled = format!(r#"{NO_BOSS}<Input name="conditionEnemyChilled" boolean="true"/>"#);
    let out = eval_build(&skills, &json!([]), party, &gems, &chilled)?;
    assert_eq!(num(&out, "CurrentChill")?, 30.0);
    Ok(())
}

#[test]
fn enemy_covered_in_ash_is_easier_to_ignite() -> Result<(), String> {
    let bolt = fire_spell("Bolt", 10.0, 10.0);
    let chance = |mods: &[&str]| num(&eval_skill(&bolt, mods, "")?, "IgniteChance");
    let plain = chance(&[])?;
    assert!(plain > 0.0 && plain < 50.0, "{plain}");
    let covered = chance(&["Nearby Enemies are Covered in Ash"])?;
    assert!((covered / plain - 2.0).abs() < 1e-9, "{covered} vs {plain}");
    Ok(())
}
