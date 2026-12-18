//! Damage, ailments, and speed of the main skill from modifier lines.

mod ailments;
mod buffs;
mod decay;
mod hits;
mod presence_and_life_cost;
mod support_colors;

use pob_poe2::calc::CalcOutput;
use serde_json::{Value, json};

use crate::common::{eval_build, gem_slot};

const NO_BOSS: &str = r#"<Input name="enemyIsBoss" string="None"/>"#;

/// Calculates a build whose main skill is `skill`, with the custom modifiers `mods` and the
/// config options `config`.
fn eval_skill(skill: &Value, mods: &[&str], config: &str) -> Result<CalcOutput, String> {
    let id = skill["id"].as_str().unwrap_or_default();
    let mods = mods.join("&#10;");
    let config = format!(r#"{NO_BOSS}<Input name="customMods" string="{mods}"/>{config}"#);
    let skills = json!([skill]);
    eval_build(&skills, &json!([]), "", &gem_slot(id, false), &config)
}
