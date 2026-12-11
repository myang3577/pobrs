//! States of the player that modifiers cause.

use crate::calc::fixtures::{START_NODE, assert_close, stats};
use crate::{Gear, Node, Spec, TestResult, item, run};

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
    assert_close(out.stat("CritPoisonDotMulti"), 1.8);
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
