//! States of the player that modifiers cause.

use serde_json::{Value, json};

use crate::calc::fixtures::{START_NODE, assert_close, run_with_mods, stats};
use crate::{Gear, Node, Spec, TestResult, data, item, run};

const ACCURATE: &str = "Hits can't be Evaded";

fn attack(
    lines: &'static [&'static str],
    config: &[&str],
) -> Result<pob_poe1::calc::Poe1CalcOutput, Box<dyn std::error::Error>> {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &["Quality: 0", "Adds 1000 to 1000 Physical Damage"],
        ),
    }];
    let spec = Spec {
        gear: &gear,
        skill: true,
        nodes: &[2],
        config,
        ..Spec::default()
    };
    run(&spec, &[START_NODE, Node(2, "Lines", "notable", lines)])
}

#[test]
fn affliction_charges_give_more_ailment_damage() -> TestResult {
    let charges = r#"<Input name="useFrenzyCharges" boolean="true"/>"#;
    let frenzy = attack(&[ACCURATE, "100% chance to Poison on Hit"], &[])?;
    let affliction = attack(
        &[
            ACCURATE,
            "100% chance to Poison on Hit",
            "Gain Affliction Charges instead of Frenzy Charges",
        ],
        &[charges],
    )?;
    let ratio = affliction.stat("PoisonDPS") / frenzy.stat("PoisonDPS");
    assert!((ratio - 1.24).abs() < 1e-2, "{ratio}");
    Ok(())
}

#[test]
fn perfect_agony_uses_the_critical_strike_multiplier_for_ailments() -> TestResult {
    let out = attack(
        &[
            ACCURATE,
            "100% chance to Poison on Hit",
            "Damage over Time Multiplier for Ailments is equal to Critical Strike Multiplier",
            "+30% to Critical Strike Multiplier",
        ],
        &[],
    )?;
    // An attack has the source damage of its ailments for each weapon only.
    assert_close(out.stat("MainHand.CritPoisonDotMulti"), 1.8);
    assert!(!out.stats.contains_key("CritPoisonDotMulti"));
    Ok(())
}

#[test]
fn critical_strike_chance_has_the_maximum_of_the_items() -> TestResult {
    let out = attack(
        &[
            ACCURATE,
            "Base Critical Strike Chance for Attacks with Weapons is 40%",
            "Maximum Critical Strike Chance is 30%",
        ],
        &[],
    )?;
    assert_close(out.stat("CritChance"), 30.0);
    Ok(())
}

#[test]
fn modifier_of_the_enemy_can_scale_with_the_charges_of_the_player() -> TestResult {
    const LINE: &str = "Adds 4 to 8 Cold Damage to Hits against you per Frenzy Charge";
    let charges = r#"<Input name="useFrenzyCharges" boolean="true"/>"#;
    let damage = |config| stats(&[LINE], config).map(|out| out.stat("ColdEnemyDamage"));
    let more = damage(&[charges])? - damage(&[])?;
    // Three charges add 6 damage each, and the enemy can deal critical strikes.
    assert!(more >= 18.0, "{more}");
    Ok(())
}

#[test]
fn overwhelm_of_the_enemy_applies_to_every_type_of_damage() -> TestResult {
    let out = stats(
        &["Hits against you Overwhelm 12% of Physical Damage Reduction"],
        &[],
    )?;
    for kind in ["Physical", "Fire", "Chaos"] {
        assert_eq!(out.stat(&format!("{kind}EnemyOverwhelm")), 12.0, "{kind}");
    }
    Ok(())
}

#[test]
fn an_ignited_player_is_burning() -> TestResult {
    let lines = &["Cannot be Chilled while Burning"];
    let chill = |mods: &[(&str, &str, Value)]| {
        let spec = Spec {
            nodes: &[2],
            ..Spec::default()
        };
        let nodes = [START_NODE, Node(2, "Lines", "normal", lines)];
        run_with_mods(data()?, mods, &spec, &nodes).map(|out| out.stat("ChillAvoidChance"))
    };
    assert_close(chill(&[])?, 0.0);
    assert_close(chill(&[("Condition:Ignited", "FLAG", json!(true))])?, 100.0);
    Ok(())
}

#[test]
fn hits_that_would_ignite_can_scorch() -> TestResult {
    let out = attack(
        &[
            ACCURATE,
            "Never deal Critical Strikes",
            "40% chance to Ignite",
            "Hits that would Ignite instead Scorch",
        ],
        &[],
    )?;
    assert_close(out.stat("ScorchChance"), 40.0);
    Ok(())
}

#[test]
fn increases_to_mana_can_apply_to_shock_effect() -> TestResult {
    let out = attack(
        &[
            ACCURATE,
            "100% chance to Shock",
            "Adds 100000 to 100000 Lightning Damage to Attacks",
            "101% increased maximum Mana",
            "Increases and reductions to Maximum Mana also apply to Shock Effect at 30% of their value",
        ],
        &[],
    )?;
    assert_close(out.stat("ShockEffectMod"), 1.3);
    Ok(())
}

#[test]
fn burning_ground_that_the_player_drops_deals_damage() -> TestResult {
    let out = attack(
        &["Drops Burning Ground while moving, dealing 1000 Fire Damage per second for 4 seconds"],
        &[r#"<Input name="enemyFireResist" number="0"/>"#],
    )?;
    assert_close(out.stat("BurningGroundDPS"), 1000.0);
    Ok(())
}
