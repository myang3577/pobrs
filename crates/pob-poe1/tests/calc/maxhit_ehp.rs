//! Focused regression tests for `PoE` 1 quadratic `PhysicalMaximumHitTaken`, elemental
//! `*MaximumHitTaken`, `SecondMinimalMaximumHitTaken`, and `TotalEHP`.

use pob_poe1::calc::Poe1CalcOutput;

use crate::{Gear, Node, START, Spec, TestResult, item, run_with_constants};

const START_NODE: Node = Node(START, "Marauder", "class_start", &[]);

fn run_no_crit(node: Node) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    run_with_constants(
        &Spec {
            nodes: &[node.0],
            config: &[r#"<Input name="enemyCritChance" number="0"/>"#],
            ..Spec::default()
        },
        &[START_NODE, node],
    )
}

#[test]
fn quadratic_physical_maximum_hit_taken_matches_exact_armour_formula() -> TestResult {
    // Marauder lvl 1 has 66 Life; +34 Life = 100 Life total.
    // With 1000 Armour and 0% flat DR, solving `hit * (1 - 1000 / (1000 + 5 * hit)) = 100`:
    //   5 * hit^2 - 500 * hit - 100_000 = 0  =>  hit = (500 + 1500) / 10 = 200.
    let node = Node(
        2,
        "ArmourAndLife",
        "notable",
        &["+34 to maximum Life", "+1000 to Armour"],
    );
    let out = run_no_crit(node)?;
    assert_eq!(out.stat("Life"), 100.0);
    assert_eq!(out.stat("Armour"), 1000.0);
    assert_eq!(out.stat("PhysicalMaximumHitTaken"), 200.0);

    // With 20% additional Physical Damage Reduction and 1000 Armour on 100 Life:
    //   a = 5 * 0.8 = 4, b = -0.2 * 1000 - 500 = -700, c = -100_000
    //   raw = (700 + sqrt(490_000 + 1_600_000)) / 8 = floor(268.21) = 268.
    let dr_node = Node(
        3,
        "ArmourLifeAndDR",
        "notable",
        &[
            "+34 to maximum Life",
            "+1000 to Armour",
            "20% additional Physical Damage Reduction",
        ],
    );
    let dr_out = run_no_crit(dr_node)?;
    assert_eq!(dr_out.stat("PhysicalMaximumHitTaken"), 268.0);
    Ok(())
}

#[test]
fn elemental_maximum_hit_taken_and_second_minimal_follow_resistances() -> TestResult {
    // 100 Life, Fire at 75% (+135% over -60% Kitava), Cold at 50% (+110%), Lightning at 0% (+60%),
    // Chaos at -60% (+0%).
    let node = Node(
        4,
        "Resists",
        "notable",
        &[
            "+34 to maximum Life",
            "+135% to Fire Resistance",
            "+110% to Cold Resistance",
            "+60% to Lightning Resistance",
        ],
    );
    let out = run_no_crit(node)?;
    assert_eq!(out.stat("Life"), 100.0);
    assert_eq!(out.stat("FireMaximumHitTaken"), 400.0);
    assert_eq!(out.stat("ColdMaximumHitTaken"), 200.0);
    assert_eq!(out.stat("LightningMaximumHitTaken"), 100.0);
    // Chaos at -60% resist => 100 / 1.6 = 62.5 -> round(62.5) = 63.
    assert_eq!(out.stat("ChaosMaximumHitTaken"), 63.0);
    // Sorted max hits: Phys 100, Chaos 63, Light 100, Cold 200, Fire 400 => 2nd minimal is 100.
    assert_eq!(out.stat("SecondMinimalMaximumHitTaken"), 100.0);
    Ok(())
}

#[test]
fn physical_taken_as_fire_conversion_smooths_physical_max_hit() -> TestResult {
    // 100 Life, 0 Armour, 50% phys taken as fire, 75% fire resist:
    // Taking 100 raw phys deals 50 phys + 50 * 0.25 = 62.5 taken -> max hit ~ 160.
    let node = Node(
        5,
        "Shift",
        "notable",
        &[
            "+34 to maximum Life",
            "+135% to Fire Resistance",
            "50% of Physical Damage from Hits taken as Fire Damage",
        ],
    );
    let out = run_no_crit(node)?;
    let phys_max = out.stat("PhysicalMaximumHitTaken");
    assert!(
        (phys_max - 160.0).abs() <= 1.0,
        "expected PhysicalMaximumHitTaken ~ 160, got {phys_max}"
    );
    Ok(())
}

#[test]
fn total_ehp_combines_pool_block_and_evade_chance() -> TestResult {
    // 100 Life, 50% melee block (Buckler 20% + 30% block node), 0 evasion / Unwavering Stance
    // against 20 melee physical damage with 0% enemy crit.
    let node = Node(
        6,
        "BlockAndPool",
        "notable",
        &[
            "+34 to maximum Life",
            "+30% Chance to Block Attack Damage",
            "Cannot Evade Enemy Attacks",
        ],
    );
    let gear = [Gear {
        slot: "Weapon 2",
        text: item("Buckler", &["Quality: 0"]),
    }];
    let out = run_with_constants(
        &Spec {
            nodes: &[6],
            gear: &gear,
            config: &[
                r#"<Input name="enemyPhysicalDamage" number="20"/>"#,
                r#"<Input name="enemyDamageType" string="Melee"/>"#,
                r#"<Input name="enemyCritChance" number="0"/>"#,
            ],
            ..Spec::default()
        },
        &[START_NODE, node],
    )?;
    assert_eq!(out.stat("BlockChance"), 50.0);
    assert_eq!(out.stat("ConfiguredNotHitChance"), 0.0);
    assert_eq!(out.stat("NumberOfDamagingHits"), 5.0);
    assert_eq!(out.stat("NumberOfMitigatedDamagingHits"), 10.0);
    assert_eq!(out.stat("TotalNumberOfHits"), 10.0);
    assert_eq!(out.stat("TotalEHP"), 200.0);
    Ok(())
}
