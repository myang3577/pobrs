//! Ailments of attacks with one and with two weapons.

use crate::calc::fixtures::{START_NODE, assert_close};
use crate::{Gear, Node, Spec, TestResult, item, run};

const RULES: Node = Node(
    2,
    "Rules",
    "notable",
    &[
        "Hits can't be Evaded",
        "Never deal Critical Strikes",
        "100% chance to Poison on Hit",
        "100% chance to cause Bleeding",
        "100% chance to Ignite",
    ],
);

fn sword(slot: &'static str, lines: &[&str]) -> Gear {
    Gear {
        slot,
        text: item("Rusted Sword", lines),
    }
}

fn attack(
    gear: &[Gear],
    lines: &'static [&'static str],
    config: &[&str],
) -> Result<pob_poe1::calc::Poe1CalcOutput, Box<dyn std::error::Error>> {
    let spec = Spec {
        gear,
        skill: true,
        nodes: &[2, 3],
        config,
        ..Spec::default()
    };
    run(
        &spec,
        &[START_NODE, RULES, Node(3, "Line", "notable", lines)],
    )
}

#[test]
fn each_weapon_inflicts_its_own_poison() -> TestResult {
    let weak = &["Quality: 0"];
    let strong = &["Quality: 0", "Adds 100 to 100 Physical Damage"];
    let stat = |gear: &[Gear], name: &str| attack(gear, &[], &[]).map(|out| out.stat(name));
    let both = [sword("Weapon 1", weak), sword("Weapon 2", strong)];
    let expected = f64::midpoint(
        stat(&[sword("Weapon 1", weak)], "PoisonDPS")?,
        stat(&[sword("Weapon 1", strong)], "PoisonDPS")?,
    );
    assert_close(stat(&both, "PoisonDPS")?, expected);
    Ok(())
}

#[test]
fn ailment_chance_is_the_average_of_both_weapons() -> TestResult {
    let out = attack(
        &[
            sword("Weapon 1", &["Quality: 0"]),
            sword("Weapon 2", &["Quality: 0", "Adds 10 to 10 Cold Damage"]),
        ],
        &[],
        &[],
    )?;
    // Only the sword in the off hand can chill.
    assert_close(out.stat("ChillDuration"), 1.0);
    assert_close(out.stat("ChillEffectMod"), 0.5);
    Ok(())
}

#[test]
fn conversion_of_hits_with_a_weapon_does_not_change_the_ailment_source() -> TestResult {
    let line =
        "100% of Physical Damage from Hits with this Weapon is Converted to a random Element";
    let bleed = |lines: &[&str]| {
        attack(&[sword("Weapon 1", lines)], &[], &[]).map(|out| out.stat("BleedDPS"))
    };
    let plain = bleed(&["Quality: 0"])?;
    assert!(plain > 0.0);
    assert_close(bleed(&["Quality: 0", line])?, plain);
    Ok(())
}

#[test]
fn poison_on_an_enemy_without_poison_gets_its_own_bonus() -> TestResult {
    const BONUS: &[&str] =
        &["Poisons you inflict on non-Poisoned Enemies deal 300% increased Damage"];
    let poison = |slow, lines, config: &[&str]| {
        let gear = [sword("Weapon 1", &["Quality: 0", slow])];
        attack(&gear, lines, config).map(|out| out.stat("PoisonDPS"))
    };
    // An attack that is slower than the duration of poison never hits a poisoned enemy.
    let slow = "90% reduced Attack Speed";
    assert_close(poison(slow, BONUS, &[])? / poison(slow, &[], &[])?, 4.0);
    let poisoned = r#"<Input name="multiplierPoisonOnEnemy" number="1"/>"#;
    assert_close(
        poison(slow, BONUS, &[poisoned])?,
        poison(slow, &[], &[poisoned])?,
    );
    Ok(())
}

#[test]
fn stack_potential_option_does_not_change_the_number_of_ignites() -> TestResult {
    let weapon = [sword(
        "Weapon 1",
        &["Quality: 0", "Adds 10 to 20 Fire Damage"],
    )];
    let option = r#"<Input name="overrideIgniteStackPotential" number="1"/>"#;
    let plain = attack(&weapon, &[], &[])?;
    let capped = attack(&weapon, &[], &[option])?;
    assert!(plain.stat("IgniteStackPotential") > 1.0);
    assert_close(capped.stat("IgniteStackPotential"), 1.0);
    assert_close(capped.stat("IgniteRollAverage"), 50.0);
    Ok(())
}

#[test]
fn off_hand_can_use_the_accuracy_of_the_main_hand() -> TestResult {
    const LINE: &str = "Off Hand Accuracy is equal to Main Hand Accuracy while wielding a Sword";
    let gear = [
        sword("Weapon 1", &["Quality: 0", "+1000 to Accuracy Rating"]),
        sword("Weapon 2", &["Quality: 0"]),
    ];
    let calculate = |lines: &'static [&'static str]| {
        let spec = Spec {
            gear: &gear,
            config: &[r#"<Input name="enemyEvasion" number="2000"/>"#],
            skill: true,
            nodes: &[2],
            ..Spec::default()
        };
        run(&spec, &[START_NODE, Node(2, "Line", "notable", lines)])
    };
    let (own, shared) = (calculate(&[])?, calculate(&[LINE])?);
    assert!(own.stat("MainHand.Accuracy") > own.stat("OffHand.Accuracy"));
    assert_close(
        shared.stat("OffHand.Accuracy"),
        shared.stat("MainHand.Accuracy"),
    );
    assert!(shared.stat("OffHand.HitChance") > own.stat("OffHand.HitChance"));
    Ok(())
}

#[test]
fn both_weapons_weight_their_dot_multiplier_with_the_crit_chance_of_the_skill() -> TestResult {
    let lines: &[&str] = &[
        "Hits can't be Evaded",
        "100% chance to Poison on Hit",
        "Damage over Time Multiplier for Ailments is equal to Critical Strike Multiplier",
    ];
    let gear = [
        sword("Weapon 1", &["Quality: 0"]),
        sword(
            "Weapon 2",
            &["Quality: 0", "200% increased Critical Strike Chance"],
        ),
    ];
    let spec = Spec {
        gear: &gear,
        skill: true,
        nodes: &[2],
        ..Spec::default()
    };
    let out = run(&spec, &[START_NODE, Node(2, "Line", "notable", lines)])?;
    // Upstream weights the poison of each weapon with `globalOutput.CritChance`, which is the
    // average of both weapons (`CalcOffence.lua:4951-4956`).
    let crit = out.stat("CritChance") / 100.0;
    assert!(out.stat("MainHand.CritChance") < out.stat("OffHand.CritChance"));
    for hand in ["MainHand", "OffHand"] {
        let crit_multi = out.stat(&format!("{hand}.CritPoisonDotMulti"));
        assert!(crit_multi > 1.0, "{hand}");
        let expected = (1.0 - crit) + crit_multi * crit;
        assert_close(out.stat(&format!("{hand}.PoisonDotMulti")), expected);
    }
    Ok(())
}
