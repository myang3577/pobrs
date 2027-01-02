//! Heavy stun buildup of hits, the buildup that replaces it, and the stun duration of the enemy.

use crate::common::builders::num;
use crate::common::client_constants::eval_with_constants;
use crate::common::{eval_build, fire_spell, gem_slot, skill_def};
use crate::skills::skill_base_mods::base_mod;
use serde_json::{Value, json};

const DAZED: &str = r#"<Input name="conditionEnemyDazed" boolean="true"/>"#;

fn heavy_stun_buildup(config: &str) -> Result<f64, String> {
    buildup("HeavyStun", &[], config)
}

/// Average buildup of `ailment` from a hit with `mods`.
fn buildup(ailment: &str, mods: &[Value], config: &str) -> Result<f64, String> {
    let mut skill = skill_def(
        "SlamTest",
        Some(1.0),
        &["Attack", "Melee"],
        &["attack", "melee", "hit"],
        &json!([{ "key": "min_phys", "value": 100.0 }, { "key": "max_phys", "value": 100.0 }]),
    );
    skill["stat_sets"][0]["base_mods"] = json!(mods);
    let skills = json!([skill]);
    let no_bases = json!([]);
    let slot = gem_slot("SlamTest", false);
    let out = eval_build(&skills, &no_bases, "", &slot, config)?;
    out.number(&format!("{ailment}BuildupAvg"))
        .ok_or_else(|| format!("missing {ailment} buildup output"))
}

#[test]
fn dazed_enemy_takes_fifty_percent_more_heavy_stun_buildup() -> Result<(), String> {
    let plain = heavy_stun_buildup("")?;
    let dazed = heavy_stun_buildup(DAZED)?;
    assert!(plain > 0.0);
    assert!((dazed / plain - 1.5).abs() < 1e-9, "{plain} vs {dazed}");
    Ok(())
}

#[test]
fn stun_buildup_applies_at_the_distance_limit() -> Result<(), String> {
    let modifier = r#"<Input name="customMods" string="30% increased Stun Buildup against enemies within 2 metres"/>"#;
    let nearby = heavy_stun_buildup(&format!(
        r#"{modifier}<Input name="enemyDistance" number="20"/>"#
    ))?;
    let distant = heavy_stun_buildup(&format!(
        r#"{modifier}<Input name="enemyDistance" number="21"/>"#
    ))?;
    assert!((nearby - distant * 1.3).abs() < 1e-9);
    assert!(distant > 0.0);
    Ok(())
}

#[test]
fn zero_enemy_distance_uses_the_default_distance() -> Result<(), String> {
    let modifier = r#"<Input name="customMods" string="30% increased Stun Buildup against enemies within 1 metre"/>"#;
    let zero = heavy_stun_buildup(&format!(
        r#"{modifier}<Input name="enemyDistance" number="0"/>"#
    ))?;
    let default = heavy_stun_buildup(modifier)?;
    let nearby = heavy_stun_buildup(&format!(
        r#"{modifier}<Input name="enemyDistance" number="10"/>"#
    ))?;
    assert!((zero - default).abs() < 1e-9, "{zero} vs {default}");
    assert!(
        (nearby - default * 1.3).abs() < 1e-9,
        "{nearby} vs {default}"
    );
    Ok(())
}

fn flag(name: &str) -> Value {
    json!({ "name": name, "mod_type": "FLAG", "value": true, "flags": 0, "keyword_flags": 0,
            "tags": [] })
}

#[test]
fn pin_buildup_takes_the_heavy_stun_modifiers_that_it_replaces() -> Result<(), String> {
    let pin = |replaces: bool, stun_mods: &[Value]| {
        let mut mods = vec![flag("PhysicalCanPin")];
        if replaces {
            mods.push(flag("PinBuildupInsteadOfHeavyStunBuildup"));
        }
        mods.extend_from_slice(stun_mods);
        buildup("Pin", &mods, "")
    };
    let increased = [base_mod("EnemyHeavyStunBuildup", "INC", 50.0)];
    let plain = pin(true, &[])?;
    assert!(plain > 0.0);
    let scaled = pin(true, &increased)?;
    assert!((scaled / plain - 1.5).abs() < 1e-9, "{scaled} {plain}");
    let more = [base_mod("EnemyHeavyStunBuildup", "MORE", -100.0)];
    assert_eq!(pin(true, &more)?, 0.0);
    // Other pins keep their own modifiers.
    let unchanged = pin(false, &increased)?;
    assert!((unchanged - plain).abs() < 1e-9);
    Ok(())
}

#[test]
fn ruthless_blow_adds_its_average_to_heavy_stun_buildup() -> Result<(), String> {
    let plain = buildup("HeavyStun", &[], "")?;
    let ruthless = [
        base_mod("RuthlessBlowMaxCount", "BASE", 3.0),
        base_mod("RuthlessBlowStunMultiplier", "BASE", 300.0),
    ];
    // One hit of three, which upstream rounds to 33%, has 300% more buildup.
    let average = buildup("HeavyStun", &ruthless, "")?;
    assert!((average / plain - 1.99).abs() < 1e-9, "{average} {plain}");
    Ok(())
}

/// The enemy is a monster, so `stun_base_duration_override_ms` of the monsters gives the base
/// duration of its stun.
#[test]
fn enemy_stun_duration_follows_the_client() -> Result<(), String> {
    let config = r#"<Input name="customMods" string="50% increased Stun Duration"/>"#;
    let duration = |ms: f64| -> Result<f64, String> {
        let out = eval_with_constants(
            &json!([fire_spell("TestSpell", 1.0, 1.0)]),
            (&gem_slot("TestSpell", false), config),
            |constants| constants.monster.stun_base_duration_override_ms = ms,
        )?;
        num(&out, "EnemyStunDuration")
    };
    assert!((duration(500.0)? - 0.75).abs() < 1e-9);
    assert!((duration(800.0)? - 1.2).abs() < 1e-9);
    Ok(())
}

#[test]
fn buildup_of_critical_hits_counts_for_the_share_of_critical_hits() -> Result<(), String> {
    let mut crit_buildup = base_mod("EnemyHeavyStunBuildup", "INC", 100.0);
    crit_buildup["tags"] = json!([{ "type": "Condition", "var": "CriticalStrike" }]);
    let average = |crit_chance: f64, mods: &[Value]| {
        let mut mods = mods.to_vec();
        mods.push(base_mod("CritChance", "OVERRIDE", crit_chance));
        buildup("HeavyStun", &mods, "")
    };
    let boosted = [crit_buildup];
    assert!((average(0.0, &boosted)? - average(0.0, &[])?).abs() < 1e-9);
    assert!((average(100.0, &boosted)? / average(100.0, &[])? - 2.0).abs() < 1e-9);
    // Half of the hits have the base buildup, the other half the one of critical hits.
    let expected = f64::midpoint(average(0.0, &boosted)?, average(100.0, &boosted)?);
    let half = average(50.0, &boosted)?;
    assert!((half - expected).abs() < 1e-9, "{half} vs {expected}");
    Ok(())
}
