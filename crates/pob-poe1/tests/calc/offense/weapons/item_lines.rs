//! Lines of a weapon that change the weapon, and stats that apply to another stat.

use crate::calc::fixtures::{START_NODE, assert_close};
use crate::{Gear, Node, Spec, TestResult, item, run};

fn attack(
    weapon: &[&str],
    lines: &'static [&'static str],
) -> Result<pob_poe1::calc::Poe1CalcOutput, Box<dyn std::error::Error>> {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", weapon),
    }];
    let spec = Spec {
        gear: &gear,
        skill: true,
        nodes: &[2],
        ..Spec::default()
    };
    run(&spec, &[START_NODE, Node(2, "Lines", "notable", lines)])
}

#[test]
fn weapon_can_have_no_physical_damage() -> TestResult {
    let out = attack(&["Quality: 0", "No Physical Damage"], &[])?;
    assert_eq!(out.stat("AverageHit"), 0.0);
    Ok(())
}

#[test]
fn weapon_can_set_its_critical_strike_chance() -> TestResult {
    let line = "This Weapon's Critical Strike Chance is 40%";
    let out = attack(&["Quality: 0", line], &["Hits can't be Evaded"])?;
    assert_close(out.stat("CritChance"), 40.0);
    Ok(())
}

#[test]
fn weapon_that_counts_as_dual_wielding_attacks_with_both_hands() -> TestResult {
    let line = "Counts as Dual Wielding";
    let dual = "50% increased Global Accuracy Rating while Dual Wielding";
    let lines = [
        "Quality: 0",
        "Adds 100 to 100 Physical Damage in Off Hand",
        dual,
    ];
    let single = attack(&lines, &["Hits can't be Evaded"])?;
    let both = attack(&[&lines[..], &[line]].concat(), &["Hits can't be Evaded"])?;
    let added = 100.0 / 2.0;
    assert!(both.stat("AverageDamage") > single.stat("AverageDamage") + added);
    assert!(both.stat("MainHand.Accuracy") > single.stat("MainHand.Accuracy"));
    Ok(())
}

#[test]
fn chance_to_poison_of_a_weapon_only_applies_to_its_attacks() -> TestResult {
    let sword = |slot, lines: &[&str]| Gear {
        slot,
        text: item("Rusted Sword", lines),
    };
    let gear = [
        sword("Weapon 1", &["Quality: 0", "40% chance to Poison on Hit"]),
        sword("Weapon 2", &["Quality: 0"]),
    ];
    let spec = Spec {
        gear: &gear,
        skill: true,
        ..Spec::default()
    };
    assert_close(run(&spec, &[START_NODE])?.stat("PoisonChance"), 20.0);
    Ok(())
}

#[test]
fn cast_speed_can_apply_to_attack_speed() -> TestResult {
    let weapon = &["Quality: 0"];
    let plain = attack(weapon, &["50% increased Cast Speed"])?;
    let shared = attack(
        weapon,
        &[
            "50% increased Cast Speed",
            "Increases and Reductions to Cast Speed apply to Attack Speed",
        ],
    )?;
    assert_close(shared.stat("Speed"), plain.stat("Speed") * 1.5);
    Ok(())
}

#[test]
fn light_radius_can_apply_to_accuracy() -> TestResult {
    let weapon = &["Quality: 0", "+100 to Accuracy Rating"];
    let plain = attack(weapon, &["50% increased Light Radius"])?;
    let shared = attack(
        weapon,
        &[
            "50% increased Light Radius",
            "Increases and Reductions to Light Radius also apply to Accuracy",
        ],
    )?;
    assert_close(shared.stat("Accuracy"), plain.stat("Accuracy") * 1.5);
    Ok(())
}
