//! Revival time of the minions of a skill (`CalcOffence.lua:1760-1764`).

use serde_json::json;

use crate::common::builders::num;
use crate::common::{eval_simple, gem_slot, skill_def};

/// Revival time of a skill with the types `types` whose minions revive.
fn revival_time(types: &[&str]) -> Result<f64, String> {
    let mut skill = skill_def("ReviveTest", Some(1.0), types, &["spell"], &json!([]));
    skill["stat_sets"][0]["base_mods"] = json!([{
        "name": "RevivingMinion", "mod_type": "FLAG", "value": true,
        "flags": 0, "keyword_flags": 0, "tags": []
    }]);
    let config = r#"<Input name="customMods" string="Minions Revive 25% faster"/>"#;
    let out = eval_simple(&json!([skill]), &gem_slot("ReviveTest", false), config)?;
    num(&out, "MinionRevivalSpeed")
}

#[test]
fn companions_revive_from_their_own_base_time() -> Result<(), String> {
    // 7.5 and 15 seconds, divided by 1.25.
    assert!((revival_time(&["Spell", "Minion"])? - 6.0).abs() < 1e-9);
    assert!((revival_time(&["Spell", "Minion", "CreatesCompanion"])? - 12.0).abs() < 1e-9);
    Ok(())
}
