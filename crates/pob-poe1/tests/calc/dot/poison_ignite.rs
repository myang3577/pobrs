//! Poison, chaos, and ignite damage-over-time interactions with enemy modifiers.

use serde_json::json;

use crate::calc::fixtures::{START_NODE, add_flag_aura, eval_main};
use crate::{Gear, Node, START, Spec, TestResult, constants, data, item};

#[test]
fn chaos_poison_chance_zero_chaos_and_dot_cap() -> TestResult {
    let mut bundle = data()?;
    let mut consts = constants()?;
    add_flag_aura(
        &mut bundle,
        &mut consts,
        "ChaosPoisonAura",
        "chaos_poison",
        "ChaosPoisonChance",
        "BASE",
        json!(50.0),
    )?;
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &["Quality: 0", "Adds 90 to 80 Physical Damage"],
        ),
    }];
    let node = Node(
        2,
        "PoisonNode",
        "notable",
        &[
            "Hits can't be Evaded",
            "Never deal Critical Strikes",
            "50% chance to Poison on Hit",
        ],
    );
    let group = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                 <Gem nameSpec=\"ChaosPoisonAura\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\" enableGlobal1=\"true\"/>\
                 </Skill>";
    let out = eval_main(
        &bundle,
        &consts,
        &Spec {
            gear: &gear,
            skill: true,
            nodes: &[2],
            groups: group,
            config: &[r#"<Input name="enemyChaosResist" number="0"/>"#],
            ..Spec::default()
        },
        &[Node(START, "Marauder", "class_start", &[]), node],
    )?;
    // 0 Chaos hit damage => ChaosPoisonChance does not inflate PoisonChance or dilute PoisonDPS.
    assert_eq!(out.stat("PoisonChance"), 50.0);
    assert!((out.stat("PoisonDPS") - 30.0).abs() < 1e-6);

    // 3.22: TotalDotDPS and FullDPS DoT totals cap at 35_791_394.0.
    let big_gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &[
                "Quality: 0",
                "Adds 20000000 to 20000000 Physical Damage",
                "Adds 20000000 to 20000000 Fire Damage",
            ],
        ),
    }];
    let big_node = Node(
        3,
        "BigDots",
        "notable",
        &[
            "Hits can't be Evaded",
            "Never deal Critical Strikes",
            "Your Hits always Ignite",
            "100% chance to cause Bleeding on Hit",
            "100% chance to Poison on Hit",
        ],
    );
    let capped = eval_main(
        &bundle,
        &consts,
        &Spec {
            gear: &big_gear,
            skill: true,
            nodes: &[3],
            config: &[
                r#"<Input name="enemyFireResist" number="0"/>"#,
                r#"<Input name="enemyChaosResist" number="0"/>"#,
                r#"<Input name="enemyArmour" number="0"/>"#,
            ],
            ..Spec::default()
        },
        &[Node(START, "Marauder", "class_start", &[]), big_node],
    )?;
    assert_eq!(capped.stat("TotalDotDPS"), 35_791_394.0);
    Ok(())
}

#[test]
fn dot_damage_uses_enemy_damage_taken_modifiers() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &["Quality: 0", "Adds 100 to 100 Fire Damage"],
        ),
    }];
    let nodes = [
        START_NODE,
        Node(
            2,
            "Ignite",
            "notable",
            &[
                "Hits can't be Evaded",
                "Your Hits always Ignite",
                "Never deal Critical Strikes",
            ],
        ),
    ];
    let dps = |config: &[&str]| -> Result<f64, Box<dyn std::error::Error>> {
        let spec = Spec {
            gear: &gear,
            skill: true,
            nodes: &[2],
            config,
            ..Spec::default()
        };
        Ok(eval_main(&data()?, &constants()?, &spec, &nodes)?.stat("IgniteDPS"))
    };
    let resist = r#"<Input name="enemyFireResist" number="0"/>"#;
    let shocked = [
        resist,
        r#"<Input name="conditionEnemyShocked" boolean="true"/>"#,
        r#"<Input name="conditionShockEffect" number="50"/>"#,
    ];
    let plain = dps(&[resist])?;
    assert!(plain > 0.0);
    assert!((dps(&shocked)? / plain - 1.5).abs() < 1e-6);
    Ok(())
}
