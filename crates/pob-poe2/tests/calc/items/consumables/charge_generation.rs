//! Flask charge generation before the global effects of skills.

use serde_json::json;

use crate::common::builders::num;
use crate::common::{eval_build, gem_slot, global_mod_skill};

#[test]
fn aura_charge_generation_is_not_part_of_the_flask_charge_output() -> Result<(), String> {
    let skills = json!([global_mod_skill(
        "ChargeAura",
        &["Spell", "Aura"],
        ("charge_gen", 1.4),
        ("FlaskChargesGenerated", "BASE"),
        ("Aura", "Charge Aura")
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

#[test]
fn cannot_use_charms_fills_slots_without_granting_charm_buffs() -> Result<(), String> {
    let mut charm = crate::common::builders::silver_charm();
    charm["name"] = json!("Ruby Charm");
    charm["charm"]["buff"] = json!(["+25% to Fire Resistance"]);
    let bases = json!([charm]);
    let items = "<Items activeItemSet=\"1\">\
        <Item id=\"1\">Rarity: NORMAL\nRuby Charm</Item>\
        <ItemSet id=\"1\"><Slot name=\"Charm 1\" itemId=\"1\" active=\"true\"/></ItemSet></Items>";
    let allowed = eval_build(
        &json!([]),
        &bases,
        items,
        "",
        r#"<Input name="customMods" string="Has 1 Charm Slot"/>"#,
    )?;
    let blocked = eval_build(
        &json!([]),
        &bases,
        items,
        "",
        r#"<Input name="customMods" string="Has 1 Charm Slot&#10;Charms cannot be used"/>"#,
    )?;
    assert_eq!(num(&allowed, "EmptyCharms")?, 0.0);
    assert_eq!(num(&blocked, "EmptyCharms")?, 0.0);
    assert_eq!(
        num(&allowed, "FireResist")? - num(&blocked, "FireResist")?,
        25.0
    );
    Ok(())
}
