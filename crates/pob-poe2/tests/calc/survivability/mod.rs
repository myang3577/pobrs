//! Defenses against hits and damage over time, from modifier lines.

mod damage_over_time;
mod evasion;
mod party_export;
mod party_members;
mod resistances;

use pob_poe2::calc::CalcOutput;
use serde_json::json;

use crate::common::eval_build;

/// Calculates a character with the custom modifiers `mods`.
fn eval_mods(mods: &[&str]) -> Result<CalcOutput, String> {
    let config = format!(
        r#"<Input name="customMods" string="{}"/>"#,
        mods.join("&#10;")
    );
    eval_build(&json!([]), &json!([]), "", "", &config)
}
