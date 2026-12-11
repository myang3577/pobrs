//! Fuses of Explosive Arrow that totems fire.

use serde_json::json;

use super::{base_mod, bundle_with, part_group, skill_data};
use crate::calc::fixtures::{START_NODE, assert_close, eval_bundle};
use crate::{Spec, TestResult};

/// Full DPS of Explosive Arrow from up to 5 totems. `is_main` selects it as the main skill, in
/// place of an attack without totems.
fn full_dps(is_main: bool, config: &[&str]) -> Result<f64, Box<dyn std::error::Error>> {
    let bundle = bundle_with("ExplosiveArrow", |skill| {
        skill["parts"] = json!(vec![json!({ "name": "", "flags": {} }); 3]);
        skill["stat_sets"][0]["base_flags"] = json!(["spell", "totem"]);
        let mut mods = skill_data(&[("duration", json!(10))]);
        mods.push(base_mod("ExplosiveArrowMaxFuseCount", "BASE", &json!(20)));
        mods.push(base_mod("ActiveTotemLimit", "BASE", &json!(4)));
        skill["base_mods"] = json!(mods);
    })?;
    let spec = Spec {
        skill: !is_main,
        groups: &part_group("ExplosiveArrow", 2),
        config,
        ..Spec::default()
    };
    Ok(eval_bundle(&spec, &[START_NODE], &bundle)?.stat("FullDPS"))
}

#[test]
fn the_totems_of_the_skill_add_fuses_for_every_main_skill() -> TestResult {
    let fire = r#"<Input name="enemyFireResist" number="0"/>"#;
    // 5 totems add 20 fuses in 4 seconds. An explosion deals 10 damage.
    for is_main in [true, false] {
        assert_close(full_dps(is_main, &[fire])?, 10.0 / 4.0);
    }
    Ok(())
}
