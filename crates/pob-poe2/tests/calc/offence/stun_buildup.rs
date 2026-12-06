//! Heavy stun buildup of hits against a dazed enemy.

use crate::common::{eval_build, gem_slot, skill_def};
use serde_json::json;

const DAZED: &str = r#"<Input name="conditionEnemyDazed" boolean="true"/>"#;

fn heavy_stun_buildup(config: &str) -> Result<f64, String> {
    let skill = skill_def(
        "SlamTest",
        Some(1.0),
        &["Attack", "Melee"],
        &["attack", "melee", "hit"],
        &json!([{ "key": "min_phys", "value": 100.0 }, { "key": "max_phys", "value": 100.0 }]),
    );
    let skills = json!([skill]);
    let no_bases = json!([]);
    let slot = gem_slot("SlamTest", false);
    let out = eval_build(&skills, &no_bases, "", &slot, config)?;
    out.number("HeavyStunBuildupAvg")
        .ok_or_else(|| "missing HeavyStunBuildupAvg output".to_owned())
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
