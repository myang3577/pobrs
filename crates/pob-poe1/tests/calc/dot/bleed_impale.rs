//! Bleed and impale damage: enemy physical reduction, movement, and crush.

use crate::{Gear, Node, START, Spec, TestResult, item, run_with_constants};

#[test]
fn bleed_moving_and_enemy_physical_reduction() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &["Quality: 0", "Adds 90 to 80 Physical Damage"],
        ),
    }];
    let mk_nodes = || {
        [
            Node(START, "Marauder", "class_start", &[]),
            Node(
                2,
                "Bleed",
                "notable",
                &[
                    "Hits can't be Evaded",
                    "Never deal Critical Strikes",
                    "100% chance to cause Bleeding on Hit",
                    "100% chance to Impale Enemies on Hit",
                ],
            ),
        ]
    };
    let moving_out = run_with_constants(
        &Spec {
            gear: &gear,
            skill: true,
            nodes: &[2],
            config: &[
                r#"<Input name="conditionEnemyMoving" boolean="true"/>"#,
                r#"<Input name="enemyArmour" number="0"/>"#,
            ],
            ..Spec::default()
        },
        &mk_nodes(),
    )?;
    // 70.0 * 3.0 (moving +200% MORE) = 210.0.
    assert!((moving_out.stat("BleedDPS") - 210.0).abs() < 1e-6);

    let pdr_out = run_with_constants(
        &Spec {
            gear: &gear,
            skill: true,
            nodes: &[2],
            config: &[
                r#"<Input name="conditionEnemyMoving" boolean="true"/>"#,
                r#"<Input name="enemyPhysicalReduction" number="20"/>"#,
                r#"<Input name="enemyArmour" number="0"/>"#,
            ],
            ..Spec::default()
        },
        &mk_nodes(),
    )?;
    // 20% enemy PDR reduces Hit, Bleed, and Impale by 20%.
    assert!((pdr_out.stat("PhysicalHitAverage") - 106.0 * 0.8).abs() < 1e-6);
    assert!((pdr_out.stat("BleedDPS") - 210.0 * 0.8).abs() < 1e-6);
    assert!((pdr_out.stat("ImpaleDPS") - (106.0 * 0.5 * 1.5 * 0.8)).abs() < 1e-6);
    Ok(())
}

#[test]
fn enemy_crushed_increases_bleed_and_impale_damage() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &["Quality: 0", "Adds 90 to 80 Physical Damage"],
        ),
    }];
    let nodes = [
        Node(START, "Marauder", "class_start", &[]),
        Node(
            2,
            "Bleed",
            "notable",
            &[
                "Hits can't be Evaded",
                "Never deal Critical Strikes",
                "100% chance to cause Bleeding on Hit",
                "100% chance to Impale Enemies on Hit",
            ],
        ),
    ];
    let run_with = |crushed: bool| {
        let crushed_input = r#"<Input name="conditionEnemyCrushed" boolean="true"/>"#;
        let mut config = vec![
            r#"<Input name="conditionEnemyMoving" boolean="true"/>"#,
            r#"<Input name="enemyPhysicalReduction" number="30"/>"#,
            r#"<Input name="enemyArmour" number="0"/>"#,
        ];
        if crushed {
            config.push(crushed_input);
        }
        run_with_constants(
            &Spec {
                gear: &gear,
                skill: true,
                nodes: &[2],
                config: &config,
                ..Spec::default()
            },
            &nodes,
        )
    };
    let plain = run_with(false)?;
    let crushed = run_with(true)?;
    // Crushed lowers 30 percent physical damage reduction to 15, so damage grows by 0.85 / 0.7.
    let ratio = 0.85 / 0.7;
    assert!((crushed.stat("BleedDPS") / plain.stat("BleedDPS") - ratio).abs() < 1e-9);
    assert!((crushed.stat("ImpaleDPS") / plain.stat("ImpaleDPS") - ratio).abs() < 1e-9);
    Ok(())
}
