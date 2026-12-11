//! Item defences, resistances, and defensive keystones.

use serde_json::{Value, json};

use crate::{Gear, Node, Spec, TestResult, base_json, data, item, run};

use crate::calc::fixtures::{START_NODE, eval_bundle};

#[test]
fn configured_stationary_armour_is_excluded_from_tree_increases() -> TestResult {
    let gear = [Gear {
        slot: "Body Armour",
        text: item("Plate Vest", &[]),
    }];
    let node = Node(
        2,
        "Inexorable",
        "notable",
        &[
            "20% increased Armour",
            "50% increased Armour while stationary",
        ],
    );
    let nodes = &[START_NODE, node];
    for stationary in [
        r#"<Input name="conditionStationary" boolean="true"/>"#,
        r#"<Input name="conditionStationary" number="1"/>"#,
    ] {
        let out = run(
            &Spec {
                gear: &gear,
                nodes: &[2],
                config: &[stationary],
                ..Spec::default()
            },
            nodes,
        )?;
        assert_eq!(out.stat("Armour"), 170.0);
        assert_eq!(out.stat("Spec:ArmourInc"), 20.0);
    }
    Ok(())
}

const FIRE: Node = Node(2, "Fire Ward", "normal", &["+90% to Fire Resistance"]);

const CI: Node = Node(
    3,
    "Chaos Inoculation",
    "keystone",
    &["Maximum Life becomes 1, Immune to Chaos Damage"],
);

const IRON: Node = Node(
    4,
    "Iron Reflexes",
    "keystone",
    &["Converts all Evasion Rating to Armour. Dexterity provides no bonus to Evasion Rating"],
);

const BLOOD: Node = Node(
    5,
    "Blood Magic",
    "keystone",
    &["Removes all mana", "Skills Reserve Life instead of Mana"],
);

const ARMOUR: Node = Node(6, "Thick Skin", "normal", &["10% increased Armour"]);

fn vest(lines: &[&str]) -> Gear {
    let mut all = vec!["Quality: 20", "ArmourBasePercentile: 1"];
    all.extend_from_slice(lines);
    Gear {
        slot: "Body Armour",
        text: item("Plate Vest", &all),
    }
}

#[test]
fn local_defence_modifiers_apply_to_the_item_only() -> TestResult {
    let gear = [vest(&[
        "+20 to Armour",
        "50% increased Armour",
        "+30 to maximum Life",
    ])];
    let spec = Spec {
        gear: &gear,
        ..Spec::default()
    };
    let out = run(&spec, &[START_NODE])?;
    // (100 base + 20 local) * 1.5 local increase * 1.2 quality.
    assert_eq!(out.stat("Armour"), 216.0);
    // The global life modifier stays global.
    assert_eq!(out.stat("Life"), 50.0 + 16.0 + 30.0);
    Ok(())
}

#[test]
fn global_increases_scale_item_armour() -> TestResult {
    let gear = [vest(&[])];
    let spec = Spec {
        gear: &gear,
        nodes: &[6],
        ..Spec::default()
    };
    let out = run(&spec, &[START_NODE, ARMOUR])?;
    assert_eq!(out.stat("Armour"), (100.0_f64 * 1.2 * 1.1).round());
    Ok(())
}

#[test]
fn shield_block_chance() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 2",
        text: item("Buckler", &["Quality: 0"]),
    }];
    let spec = Spec {
        gear: &gear,
        ..Spec::default()
    };
    let out = run(&spec, &[START_NODE])?;
    assert_eq!(out.stat("BlockChance"), 20.0);
    assert_eq!(out.stat("SpellBlockChance"), 0.0);
    Ok(())
}

#[test]
fn resistances_cap_and_report_overcap() -> TestResult {
    let input = "<Input number=\"0\" name=\"resistancePenalty\"/>";
    let spec = Spec {
        nodes: &[2],
        config: &[input],
        ..Spec::default()
    };
    let out = run(&spec, &[START_NODE, FIRE])?;
    assert_eq!(out.stat("FireResist"), 75.0);
    assert_eq!(out.stat("FireResistTotal"), 90.0);
    assert_eq!(out.stat("FireResistOverCap"), 15.0);
    assert_eq!(out.stat("ColdResistOverCap"), 0.0);
    Ok(())
}

#[test]
fn missing_resistance_stops_at_the_resistance_floor() -> TestResult {
    let input = "<Input number=\"0\" name=\"resistancePenalty\"/>";
    let spec = Spec {
        nodes: &[2],
        config: &[input],
        ..Spec::default()
    };
    let curse = Node(2, "Fire Curse", "normal", &["-250% to Fire Resistance"]);
    let out = run(&spec, &[START_NODE, curse])?;
    assert_eq!(out.stat("FireResistTotal"), -250.0);
    assert_eq!(out.stat("FireResist"), -200.0);
    assert_eq!(out.stat("MissingFireResist"), 275.0);
    Ok(())
}

#[test]
fn blind_above_the_maximum_effect_leaves_the_minimum_enemy_hit_chance() -> TestResult {
    let spec = Spec {
        nodes: &[2],
        config: &[r#"<Input name="conditionEnemyBlinded" boolean="true"/>"#],
        ..Spec::default()
    };
    let evade = |lines: &'static [&'static str]| {
        run(&spec, &[START_NODE, Node(2, "Blind", "notable", lines)])
            .map(|out| out.stat("MeleeEvadeChance"))
    };
    assert!(evade(&["+500 to Evasion Rating"])? < 95.0);
    // The Blind accuracy multiplier stops at zero, so the enemy keeps its 5% minimum hit chance.
    let strong = evade(&["+500 to Evasion Rating", "500% increased Blind Effect"])?;
    assert_eq!(strong, 95.0);
    Ok(())
}

#[test]
fn chaos_inoculation_sets_life_to_one() -> TestResult {
    let out = run(
        &Spec {
            nodes: &[3],
            ..Spec::default()
        },
        &[START_NODE, CI],
    )?;
    assert_eq!(out.stat("Life"), 1.0);
    assert_eq!(out.flags.get("ChaosInoculation"), Some(&true));
    Ok(())
}

#[test]
fn iron_reflexes_converts_evasion_to_armour() -> TestResult {
    let gear = [Gear {
        slot: "Body Armour",
        text: item("Shagreen Vest", &["Quality: 0", "EvasionBasePercentile: 1"]),
    }];
    let plain = run(
        &Spec {
            gear: &gear,
            ..Spec::default()
        },
        &[START_NODE, IRON],
    )?;
    // 100 from the item and 15 base, with 2 percent increased Evasion from 14 Dex.
    assert_eq!(plain.stat("Evasion"), 117.0);
    assert_eq!(plain.stat("Armour"), 0.0);
    let spec = Spec {
        gear: &gear,
        nodes: &[4],
        ..Spec::default()
    };
    let out = run(&spec, &[START_NODE, IRON])?;
    assert_eq!(out.stat("Armour"), 115.0);
    assert_eq!(out.stat("Evasion"), 0.0);
    Ok(())
}

#[test]
fn blood_magic_removes_mana() -> TestResult {
    let out = run(
        &Spec {
            nodes: &[5],
            ..Spec::default()
        },
        &[START_NODE, BLOOD],
    )?;
    assert_eq!(out.stat("Mana"), 0.0);
    Ok(())
}

#[test]
fn against_you_attack_damage_mod_raises_enemy_physical_damage() -> TestResult {
    let base = run(&Spec::default(), &[START_NODE])?;
    let mod_node = Node(
        6,
        "EnemyPhys",
        "notable",
        &["Adds 3 to 9 Physical Damage to Attacks against you"],
    );
    let boosted = run(
        &Spec {
            nodes: &[6],
            ..Spec::default()
        },
        &[START_NODE, mod_node],
    )?;
    let diff = boosted.stat("totalEnemyDamageIn") - base.stat("totalEnemyDamageIn");
    assert!((diff - 6.0).abs() < 1e-6, "diff={diff}");
    assert!(boosted.stat("PhysicalEnemyDamage") > base.stat("PhysicalEnemyDamage"));
    Ok(())
}

#[test]
fn maximum_resistance_can_need_armour_on_all_items() -> TestResult {
    let mut bundle = data()?;
    let armour = json!({
        "armour_min": 50, "armour_max": 50, "evasion_min": 0, "evasion_max": 0,
        "energy_shield_min": 0, "energy_shield_max": 0, "ward_min": 0, "ward_max": 0,
        "block_chance": 0, "movement_penalty": 0
    });
    for kind in ["Helmet", "Gloves", "Boots"] {
        let base = base_json(&format!("Test {kind}"), kind, &armour, &Value::Null);
        bundle.bases.push(serde_json::from_value(base)?);
    }
    let worn = |slot, base: &str| Gear {
        slot,
        text: item(base, &[]),
    };
    let gear = [
        worn("Body Armour", "Plate Vest"),
        worn("Helmet", "Test Helmet"),
        worn("Gloves", "Test Gloves"),
        worn("Boots", "Test Boots"),
    ];
    let fire = |gear: &[Gear]| -> Result<f64, Box<dyn std::error::Error>> {
        let line = &[
            "+1% to all maximum Elemental Resistances if Equipped Helmet, Body Armour, Gloves, and Boots all have Armour",
            "+300% to Fire Resistance",
        ];
        let spec = Spec {
            gear,
            nodes: &[2],
            ..Spec::default()
        };
        let nodes = [START_NODE, Node(2, "Armour", "notable", line)];
        Ok(eval_bundle(&spec, &nodes, &bundle)?.stat("FireResist"))
    };
    assert_eq!(fire(&gear[..3])?, 75.0);
    assert_eq!(fire(&gear)?, 76.0);
    Ok(())
}
