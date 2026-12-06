//! Mirage Archer: the mirage copy of the main skill and its share of combined and full DPS.

use serde_json::{Value, json};

use crate::calc::fixtures::{START_NODE, assert_close, run_with_mods, set_skill_data};
use crate::{Gear, Spec, TestResult, data, item};

const GROUP: &str = "<Skill enabled=\"true\" includeInFullDPS=\"true\" mainActiveSkill=\"1\" \
     slot=\"Weapon 1\"><Gem nameSpec=\"TestStrike\" level=\"1\" quality=\"0\" enabled=\"true\" \
     count=\"1\"/></Skill>";

/// Calculates `TestStrike` with a 100 damage sword and the given player modifiers.
fn strike(
    mirage: bool,
    mods: &[(&str, &str, Value)],
) -> Result<pob_poe1::calc::Poe1CalcOutput, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    if mirage {
        set_skill_data(
            &mut bundle,
            "TestStrike",
            "triggeredByMirageArcher",
            &json!(true),
        )?;
    }
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0", "Physical Damage: 100"]),
    }];
    let spec = Spec {
        gear: &gear,
        groups: GROUP,
        ..Spec::default()
    };
    run_with_mods(bundle, mods, &spec, &[START_NODE])
}

fn mirage_mods(count: f64) -> [(&'static str, &'static str, Value); 3] {
    [
        ("MirageArcherLessDamage", "BASE", json!(-50.0)),
        ("MirageArcherLessAttackSpeed", "BASE", json!(-50.0)),
        ("MirageArcherMaxCount", "BASE", json!(count)),
    ]
}

#[test]
fn mirage_archers_add_less_damage_and_speed_copies_to_combined_and_full_dps() -> TestResult {
    let plain = strike(false, &mirage_mods(2.0))?;
    let out = strike(true, &mirage_mods(2.0))?;
    let total = out.stat("TotalDPS");
    assert!(total > 0.0);
    assert_close(total, plain.stat("TotalDPS"));
    // Each mirage deals 50% less damage at 50% less attack speed: 2 * 0.5 * 0.5 = 0.5.
    assert_close(out.stat("MirageDPS"), total * 0.5);
    assert_close(out.stat("CombinedDPS"), total * 1.5);
    assert_close(out.stat("FullDPS"), total * 1.5);
    assert!(!plain.stats.contains_key("MirageDPS"));
    assert_close(plain.stat("FullDPS"), total);
    Ok(())
}

#[test]
fn mirage_archer_without_a_mirage_count_adds_no_dps() -> TestResult {
    let out = strike(true, &mirage_mods(0.0))?;
    assert_close(out.stat("MirageDPS"), 0.0);
    assert_close(out.stat("CombinedDPS"), out.stat("TotalDPS"));
    Ok(())
}

#[test]
fn mirage_archers_add_single_stack_poison_dps() -> TestResult {
    let mut mods = mirage_mods(2.0).to_vec();
    mods.push(("PoisonChance", "BASE", json!(100.0)));
    let plain = strike(false, &mods)?;
    let out = strike(true, &mods)?;
    let poison = out.stat("PoisonDPS");
    assert!(poison > 0.0);
    assert!(out.stat("PoisonStacks") > 1.0);
    // Each mirage poison deals 50% less damage; upstream adds one stack per mirage.
    let mirage_poison = poison * 0.5 * 2.0;
    assert_close(
        out.stat("MirageDPS"),
        out.stat("TotalDPS") * 0.5 + mirage_poison,
    );
    assert_close(
        out.stat("CombinedDPS") - plain.stat("CombinedDPS"),
        out.stat("TotalDPS") * 0.5 + mirage_poison,
    );
    Ok(())
}
