//! Tincture snapshot timing, empty-flask charge counting, and local effect partitioning.

use pob_data_gen::game_data::GameDataBundle;
use serde_json::{Value, json};

use crate::calc::fixtures::{START_NODE, eval_bundle};
use crate::{Gear, Node, Spec, TestResult, base_json, data, item};

pub(in crate::calc) fn tincture_bundle() -> Result<GameDataBundle, serde_json::Error> {
    let mut bundle = data()?;
    for name in ["Ashbark Tincture", "Prismatic Tincture"] {
        let mut base = base_json(name, "Tincture", &Value::Null, &Value::Null);
        base["tincture"] = json!({"mana_burn": 1.0, "cooldown": 8.0});
        bundle.bases.push(serde_json::from_value(base)?);
    }
    Ok(bundle)
}

#[test]
fn flask_conditioned_tincture_effect_uses_pre_flask_snapshot() -> TestResult {
    let gear = [
        Gear {
            slot: "Flask 1",
            text: item("Granite Flask", &[]),
        },
        Gear {
            slot: "Flask 2",
            text: item("Ashbark Tincture", &["+100 to Armour"]),
        },
    ];
    let effect = r#"<Input name="customMods" string="100% increased Effect of Tinctures while using a Flask"/>"#;
    let using = r#"<Input name="conditionUsingFlask" boolean="true"/>"#;
    let bundle = tincture_bundle()?;
    // Granite Flask grants 1500 base Armour; the active flask itself must not enable
    // `UsingFlask` before `TinctureEffect` is captured (`CalcPerform.lua:1910-1912`).
    let pre_flask = eval_bundle(
        &Spec {
            gear: &gear,
            config: &[effect],
            ..Spec::default()
        },
        &[START_NODE],
        &bundle,
    )?;
    assert_eq!(pre_flask.stat("Armour"), 1600.0);

    // When `UsingFlask` is already set before flask application, the 100% inc doubles the tincture.
    let explicit = eval_bundle(
        &Spec {
            gear: &gear,
            config: &[effect, using],
            ..Spec::default()
        },
        &[START_NODE],
        &bundle,
    )?;
    assert_eq!(explicit.stat("Armour"), 1700.0);
    Ok(())
}

#[test]
fn active_tincture_is_excluded_from_empty_flask_charge_generation() -> TestResult {
    let node = Node(
        2,
        "Empty Flask Charges",
        "notable",
        &["Flasks gain 1 charges per empty Flask Slot every 1 seconds"],
    );
    let nodes = [START_NODE, node];
    let bundle = tincture_bundle()?;
    let with_tincture = eval_bundle(
        &Spec {
            gear: &[Gear {
                slot: "Flask 1",
                text: item("Ashbark Tincture", &[]),
            }],
            nodes: &[2],
            ..Spec::default()
        },
        &nodes,
        &bundle,
    )?;
    // Tinctures do not occupy `env.flasks`, so all 5 flask slots remain empty.
    assert_eq!(with_tincture.stat("FlaskChargeGen"), 5.0);

    let with_flask = eval_bundle(
        &Spec {
            gear: &[
                Gear {
                    slot: "Flask 1",
                    text: item("Ashbark Tincture", &[]),
                },
                Gear {
                    slot: "Flask 2",
                    text: item("Granite Flask", &[]),
                },
            ],
            nodes: &[2],
            ..Spec::default()
        },
        &nodes,
        &bundle,
    )?;
    assert_eq!(with_flask.stat("FlaskChargeGen"), 4.0);
    Ok(())
}

#[test]
fn non_inc_tincture_effect_mod_stays_global_instead_of_local() -> TestResult {
    let bundle = tincture_bundle()?;
    // `calcLocal` removes only `INC` `TinctureEffect` with zero flags (`Item.lua:2239, 2496`).
    // A `MORE` `TinctureEffect` line on a tincture item must remain in the global mod list and
    // must not contribute to the tincture's local `INC` effect.
    let gear = [Gear {
        slot: "Flask 1",
        text: item(
            "Ashbark Tincture",
            &["100% more Effect of Tinctures", "+100 to Armour"],
        ),
    }];
    let out = eval_bundle(
        &Spec {
            gear: &gear,
            ..Spec::default()
        },
        &[START_NODE],
        &bundle,
    )?;
    assert_eq!(out.stat("Armour"), 100.0);
    Ok(())
}

#[test]
fn tincture_effect_without_flasks_ignores_the_active_flasks() -> TestResult {
    let gear = [Gear {
        slot: "Flask 1",
        text: item("Granite Flask", &[]),
    }];
    let spec = Spec {
        gear: &gear,
        nodes: &[2],
        ..Spec::default()
    };
    let line = &["Tinctures applied to you have 30% increased Effect while affected by no Flasks"];
    let node = Node(2, "Tincture", "notable", line);
    let out = eval_bundle(&spec, &[START_NODE, node], &tincture_bundle()?)?;
    assert_eq!(out.stat("TinctureEffect"), 30.0);
    Ok(())
}
