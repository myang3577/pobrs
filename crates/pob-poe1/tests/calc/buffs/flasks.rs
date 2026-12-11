//! Flasks in a slot that an item disables.

use serde_json::{Value, json};

use super::tinctures::tincture_bundle;
use crate::calc::fixtures::{START_NODE, eval_bundle};
use crate::{Gear, Spec, TestResult, base_json, item};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// The stat `stat` with `flask` in the fifth slot and a belt that disables the slot.
fn stat_of(stat: &str, flask: &str, config: &[&str]) -> Res<f64> {
    let mut bundle = tincture_bundle()?;
    let mut life = base_json("Life Flask", "Flask", &Value::Null, &Value::Null);
    life["flask"] = json!({"life": 1000, "mana": 0, "duration": 5, "charges_used": 20,
                           "charges_max": 40, "buff": []});
    bundle.bases.push(serde_json::from_value(life)?);
    let gear = [
        Gear {
            slot: "Belt",
            text: item("Test Belt", &["Can't use Flask in Fifth Slot"]),
        },
        Gear {
            slot: "Flask 5",
            text: item(flask, &["+100 to Armour"]),
        },
    ];
    let spec = Spec {
        gear: &gear,
        config,
        skill: true,
        ..Spec::default()
    };
    Ok(eval_bundle(&spec, &[START_NODE], &bundle)?.stat(stat))
}

#[test]
fn a_flask_in_a_disabled_slot_has_no_effect() -> TestResult {
    let ignore = r#"<Input name="ignoreItemDisablers" boolean="true"/>"#;
    assert_eq!(stat_of("Armour", "Granite Flask", &[])?, 0.0);
    assert_eq!(stat_of("Armour", "Granite Flask", &[ignore])?, 1600.0);
    Ok(())
}

#[test]
fn a_line_that_disables_a_flask_slot_does_not_disable_a_tincture() -> TestResult {
    assert_eq!(stat_of("Armour", "Ashbark Tincture", &[])?, 100.0);
    Ok(())
}

#[test]
fn a_life_flask_in_a_disabled_slot_keeps_its_recovery() -> TestResult {
    assert_eq!(stat_of("LifeFlaskRecovery", "Life Flask", &[])?, 1000.0);
    assert_eq!(stat_of("LifeFlaskCharges", "Life Flask", &[])?, 0.0);
    Ok(())
}
