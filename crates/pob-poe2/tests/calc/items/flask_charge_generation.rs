//! Flask charge generation before the global effects of skills.

use serde_json::json;

use crate::common::builders::num;
use crate::common::{eval_build, gem_slot, global_mod_skill};

#[test]
fn aura_charge_generation_is_not_part_of_the_flask_charge_output() -> Result<(), String> {
    let skills = json!([global_mod_skill(
        "ChargeAura",
        &["Spell", "Aura"],
        ("charge_gen", 1.0),
        ("FlaskChargesGenerated", "BASE", Some(1.4)),
        ("Aura", "Charge Aura"),
    )]);
    let out = eval_build(
        &skills,
        &json!([]),
        "",
        &gem_slot("ChargeAura", true),
        r#"<Input name="customMods" string="Flasks gain 0.17 charges per Second"/>"#,
    )?;
    assert!((num(&out, "FlaskChargeGen")? - 0.17).abs() < 1e-9);
    Ok(())
}
