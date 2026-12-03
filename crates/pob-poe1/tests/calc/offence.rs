//! Main skill offence.

use crate::{Gear, Node, START, Spec, TestResult, item, run};

const START_NODE: Node = Node(START, "Marauder", "class_start", &[]);

#[test]
fn attack_skill_speed_crit_and_damage() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0", "Physical Damage: 15"]),
    }];
    let spec = Spec {
        gear: &gear,
        skill: true,
        ..Spec::default()
    };
    let out = run(&spec, &[START_NODE])?;
    assert_eq!(out.stat("Speed"), 1.5);
    assert_eq!(out.stat("CritChance"), 5.0);
    assert_eq!(out.stat("CritMultiplier"), 1.5);
    // 6 percent increased melee physical damage from 32 Strength.
    // The physical hit rounds to whole numbers: 15 * 1.06 = 15.9.
    let hit = 16.0 * (1.0 + 0.05 * 0.5);
    let chance = out.stat("AccuracyHitChance");
    assert!((5.0..=100.0).contains(&chance));
    assert!((out.stat("AverageDamage") - hit * chance / 100.0).abs() < 1e-9);
    assert!((out.stat("TotalDPS") - out.stat("AverageDamage") * 1.5).abs() < 1e-9);
    Ok(())
}

#[test]
fn build_without_skill_has_no_offence_stats() -> TestResult {
    let out = run(&Spec::default(), &[START_NODE])?;
    assert!(!out.stats.contains_key("TotalDPS"));
    Ok(())
}
