//! Corpses that a skill creates.

use serde_json::{Value, json};

use super::{base_mod, bundle_with, calculate};
use crate::TestResult;
use crate::calc::fixtures::assert_close;

#[test]
fn corpse_life_uses_the_table_of_monsters_and_the_increase() -> TestResult {
    let life = |level: f64| -> Result<f64, Box<dyn std::error::Error>> {
        let bundle = bundle_with("Corpses", |skill| {
            skill["stat_sets"][0]["base_flags"] = json!(["spell", "corpse"]);
            skill["base_mods"] = Value::Array(vec![
                base_mod("CorpseLevel", "BASE", &json!(level)),
                base_mod("CorpseLife", "INC", &json!(50)),
            ]);
        })?;
        let out = calculate(&bundle, "Corpses", 1)?;
        assert_close(out.stat("CorpseLevel"), level);
        assert_close(out.stat("CorpseLife"), out.stat("BaseCorpseLife") * 1.5);
        Ok(out.stat("CorpseLife"))
    };
    assert!(life(40.0)? > 0.0);
    Ok(())
}
