//! Breakdowns of the offence of the main skill in the Calcs tab.

use pob_poe2::calc::CalcOutput;
use serde_json::json;

use crate::common::{calcs_output, fire_dot_spell, gem_slot};

fn lines(out: &CalcOutput, name: &str) -> Result<Vec<String>, String> {
    out.breakdowns
        .as_ref()
        .and_then(|b| b.get(name))
        .map(|b| b.lines.clone())
        .ok_or_else(|| format!("no breakdown {name}"))
}

#[test]
fn skill_damage_over_time_shows_its_steps_and_the_resistance_of_the_enemy() -> Result<(), String> {
    let dot = fire_dot_spell("Test", 100.0);
    let config =
        r#"<Input name="enemyIsBoss" string="None"/><Input name="enemyFireResist" number="29"/>"#;
    let out = calcs_output(
        &json!({ "skills": [dot] }),
        "",
        &gem_slot("Test", false),
        config,
    )?;
    // `CalcOffence.lua:6455-6483`.
    assert_eq!(
        lines(&out, "FireDot")?,
        [
            "100.0 ^8(base damage per second)",
            "x 0.710 ^8(effective DPS modifier)",
            "= 71.0 ^8per second",
        ]
    );
    assert_eq!(
        lines(&out, "FireDotEffMult")?,
        [
            "Enemy resistance: 29%",
            "Effective DPS modifier:",
            "x 0.71 ^8(resistance)",
            "= 0.710",
        ]
    );
    Ok(())
}
