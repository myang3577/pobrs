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
