//! Flasks in a slot that an item disables, flask recovery, and flask charges.

use pob_data_gen::game_data::GameDataBundle;
use serde_json::{Value, json};

use super::tinctures::tincture_bundle;
use crate::calc::fixtures::{START_NODE, SkillSpec, add_skill, eval_bundle};
use crate::{Gear, Node, Spec, TestResult, base_json, item};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// The tincture data with a life flask that recovers 1000 life in 5 seconds.
fn flask_bundle() -> Res<GameDataBundle> {
    let mut bundle = tincture_bundle()?;
    let mut life = base_json("Life Flask", "Flask", &Value::Null, &Value::Null);
    life["flask"] = json!({"life": 1000, "mana": 0, "duration": 5, "charges_used": 20,
                           "charges_max": 40, "buff": []});
    bundle.bases.push(serde_json::from_value(life)?);
    Ok(bundle)
}

/// The stat `stat` with `flask` in the fifth slot and a belt that disables the slot.
fn stat_of(stat: &str, flask: &str, config: &[&str]) -> Res<f64> {
    let bundle = flask_bundle()?;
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

/// Life recovery and fire resistance with a life flask whose effect stays, a flask recovery line
/// that needs a curse, and the curse `config` on the player.
fn cursed_flask(config: &[&str]) -> Res<(f64, f64)> {
    let mut bundle = flask_bundle()?;
    let curse = SkillSpec {
        types: &["Spell", "AppliesCurse"],
        tags: json!([{"type": "GlobalEffect", "effectType": "Curse"}]),
        mod_type: "BASE",
        ..SkillSpec::spell(
            "ElementalWeakness",
            "curse_fire_resistance",
            [-10.0, -10.0],
            "FireResist",
        )
    };
    add_skill(&mut bundle, &curse)?;
    let lines = [
        "100% increased Life Recovery from Flasks while Cursed",
        "Life Flask Effects are not removed when Unreserved Life is Filled",
    ];
    let gear = [
        Gear {
            slot: "Belt",
            text: item("Test Belt", &lines),
        },
        Gear {
            slot: "Flask 1",
            text: item("Life Flask", &[]),
        },
    ];
    let spec = Spec {
        gear: &gear,
        config,
        skill: true,
        ..Spec::default()
    };
    let out = eval_bundle(&spec, &[START_NODE], &bundle)?;
    Ok((out.stat("LifeRecovery"), out.stat("FireResist")))
}

#[test]
fn flask_recovery_comes_before_the_curses_on_the_player() -> TestResult {
    // Upstream calculates the flask recovery before it applies the curses on the player
    // (`CalcPerform.lua:3216, 3262`). With a Divine Life Flask, both give 685.71 life recovery.
    let (plain, resist) = cursed_flask(&[])?;
    let cursed = r#"<Input name="playerCursedWithElementalWeakness" number="1"/>"#;
    let (recovery, cursed_resist) = cursed_flask(&[cursed])?;
    assert!(plain > 0.0, "{plain}");
    assert_eq!(recovery, plain);
    assert!(cursed_resist < resist, "{cursed_resist} {resist}");
    Ok(())
}

/// Bleeding without crits, and the line of Khatal's Weeping.
const KHATALS_WEEPING: &[&str] = &[
    "Never deal Critical Strikes",
    "100% chance to cause Bleeding on Hit",
    "On non-channelling Attack, set a Life Flask with greater than 50% of maximum Charges \
     remaining to 50% For each Charge removed this way, that Attack gains +2% to Damage over \
     time Multiplier",
];

#[test]
fn an_attack_reads_the_charges_of_a_life_flask_before_its_hits() -> TestResult {
    let gear = [
        Gear {
            slot: "Weapon 1",
            text: item("Rusted Sword", &["Quality: 0"]),
        },
        Gear {
            slot: "Flask 1",
            text: item("Life Flask", &[]),
        },
    ];
    let spec = Spec {
        gear: &gear,
        skill: true,
        nodes: &[2],
        ..Spec::default()
    };
    let nodes = [START_NODE, Node(2, "Line", "notable", KHATALS_WEEPING)];
    let out = eval_bundle(&spec, &nodes, &flask_bundle()?)?;
    // 50% of 40 charges are removed: 1 + 20 * 2% (`CalcOffence.lua:569-570`).
    let multi = out.stat("MainHand.BleedDotMulti");
    assert!((multi - 1.4).abs() < 1e-9, "{multi}");
    Ok(())
}

#[test]
fn flask_type_effect_and_silver_flask_key_by_base_id() -> TestResult {
    let mut bundle = flask_bundle()?;
    // Rename the Granite Flask base but keep its internal Metadata base_id.
    let mut renamed = base_json("Renamed Granite", "Flask", &Value::Null, &Value::Null);
    renamed["base_id"] = json!("Metadata/Items/Flasks/FlaskUtility5");
    renamed["flask"] = json!({"life": 0, "mana": 0, "duration": 6, "charges_used": 30,
                              "charges_max": 60, "buff": ["+1000 to Armour"]});
    bundle.bases.push(serde_json::from_value(renamed)?);

    // Give a different base_id to a flask whose display name is "Silver Flask".
    let mut fake_silver = base_json("Silver Flask", "Flask", &Value::Null, &Value::Null);
    fake_silver["base_id"] = json!("Metadata/Items/Flasks/FlaskUtilityOther");
    fake_silver["flask"] = json!({"life": 0, "mana": 0, "duration": 5, "charges_used": 40,
                                  "charges_max": 60, "buff": []});
    bundle.bases.push(serde_json::from_value(fake_silver)?);

    // Give the Silver Flask base_id to a renamed flask.
    let mut real_silver = base_json("Renamed Silver", "Flask", &Value::Null, &Value::Null);
    real_silver["base_id"] = json!("Metadata/Items/Flasks/FlaskUtility14");
    real_silver["flask"] = json!({"life": 0, "mana": 0, "duration": 5, "charges_used": 40,
                                  "charges_max": 60, "buff": []});
    bundle.bases.push(serde_json::from_value(real_silver)?);

    let granite_gear = [Gear {
        slot: "Flask 1",
        text: item("Renamed Granite", &[]),
    }];
    let nodes = [
        START_NODE,
        Node(
            2,
            "Flask",
            "notable",
            &["Granite Flasks applied to you have 50% increased Effect"],
        ),
    ];
    let spec = Spec {
        gear: &granite_gear,
        nodes: &[2],
        skill: true,
        ..Spec::default()
    };
    // 1000 * 1.5 = 1500 Armour via GraniteFlaskEffect keyed by base_id.
    let armour = eval_bundle(&spec, &nodes, &bundle)?.stat("Armour");
    assert!((armour - 1500.0).abs() < 1e-6, "{armour}");

    let fake_spec = Spec {
        gear: &[Gear {
            slot: "Flask 1",
            text: item("Silver Flask", &[]),
        }],
        skill: true,
        ..Spec::default()
    };
    let real_spec = Spec {
        gear: &[Gear {
            slot: "Flask 1",
            text: item("Renamed Silver", &[]),
        }],
        skill: true,
        ..Spec::default()
    };
    let fake_speed = eval_bundle(&fake_spec, &[START_NODE], &bundle)?.stat("Speed");
    let real_speed = eval_bundle(&real_spec, &[START_NODE], &bundle)?.stat("Speed");
    assert!(
        real_speed > fake_speed,
        "Silver Flask Onslaught must key by base_id, got real={real_speed} fake={fake_speed}"
    );
    Ok(())
}
