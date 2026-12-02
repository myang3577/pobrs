//! Focused regression tests for `PoE` 1 quadratic `PhysicalMaximumHitTaken`, elemental
//! `*MaximumHitTaken`, `SecondMinimalMaximumHitTaken`, and `TotalEHP`.

use pob_poe1::calc::Poe1CalcOutput;
use serde_json::json;

use super::wave4_defence_cluster_fixes::{add_flag_aura, eval_main};
use crate::{Gear, Node, START, Spec, TestResult, constants, data, item, run_with_constants};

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
                r#"<Input name="enemyIsBoss" string="None"/>"#,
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

#[test]
fn p1_3_13_partial_enemy_damage_preserves_boss_defaults() -> TestResult {
    let mut consts = constants()?;
    let mut val = serde_json::to_value(&consts)?;
    val["misc_constants"]["pinnacleBossDPSMult"] = json!(1.0);
    consts = serde_json::from_value(val)?;
    let bundle = data()?;
    let boss_out = eval_main(
        &bundle,
        &consts,
        &Spec {
            config: &[
                r#"<Input name="enemyPhysicalDamage" number="50"/>"#,
                r#"<Input name="enemyCritChance" number="0"/>"#,
            ],
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    assert_eq!(boss_out.stat("PhysicalEnemyDamage"), 50.0);
    assert_eq!(boss_out.stat("FireEnemyDamage"), 150.0);
    assert_eq!(boss_out.stat("ChaosEnemyDamage"), 60.0);

    let none_out = eval_main(
        &bundle,
        &consts,
        &Spec {
            config: &[
                r#"<Input name="enemyIsBoss" string="None"/>"#,
                r#"<Input name="enemyPhysicalDamage" number="50"/>"#,
                r#"<Input name="enemyCritChance" number="0"/>"#,
            ],
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    assert_eq!(none_out.stat("PhysicalEnemyDamage"), 50.0);
    assert_eq!(none_out.stat("FireEnemyDamage"), 0.0);
    Ok(())
}

#[test]
fn p1_3_14_and_3_15_not_hit_100_and_prevented_life_loss_no_nan() -> TestResult {
    let mut bundle = data()?;
    let mut consts = constants()?;
    let mut val = serde_json::to_value(&consts)?;
    val["misc_constants"]["DodgeChanceCap"] = json!(100.0);
    consts = serde_json::from_value(val)?;
    add_flag_aura(
        &mut bundle,
        &mut consts,
        "FullDodgeAura",
        "attack_dodge",
        "AttackDodgeChance",
        "BASE",
        json!(100.0),
    )?;
    add_flag_aura(
        &mut bundle,
        &mut consts,
        "FullPrevAura",
        "life_loss_prevented",
        "LifeLossPrevented",
        "BASE",
        json!(100.0),
    )?;
    add_flag_aura(
        &mut bundle,
        &mut consts,
        "PartialPrevAura",
        "life_loss_prevented_partial",
        "LifeLossPrevented",
        "BASE",
        json!(30.0),
    )?;

    let dodge_group = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                       <Gem nameSpec=\"FullDodgeAura\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\" enableGlobal1=\"true\"/>\
                       </Skill>";
    let dodge_out = eval_main(
        &bundle,
        &consts,
        &Spec {
            groups: dodge_group,
            config: &[
                r#"<Input name="enemyPhysicalDamage" number="20"/>"#,
                r#"<Input name="enemyDamageType" string="Melee"/>"#,
            ],
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    assert_eq!(dodge_out.stat("ConfiguredNotHitChance"), 100.0);
    assert!(!dodge_out.stats.contains_key("TotalEHP"));
    assert!(!dodge_out.stats.contains_key("TotalNumberOfHits"));

    let prev_group = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                      <Gem nameSpec=\"FullPrevAura\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\" enableGlobal1=\"true\"/>\
                      </Skill>";
    let prev_out = eval_main(
        &bundle,
        &consts,
        &Spec {
            groups: prev_group,
            config: &[
                r#"<Input name="enemyPhysicalDamage" number="500"/>"#,
                r#"<Input name="enemyFireDamage" number="500"/>"#,
            ],
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    assert!(!prev_out.stat("TotalEHP").is_nan());
    assert!(!prev_out.stat("PhysicalMaximumHitTaken").is_nan());

    // 3.14: 100 Life with 30% LifeLossPrevented -> ceil(overkill) and floor(hitPoolRemaining).
    let partial_group = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                         <Gem nameSpec=\"PartialPrevAura\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\" enableGlobal1=\"true\"/>\
                         </Skill>";
    let node = Node(2, "LifeNode", "notable", &["+34 to maximum Life"]);
    let partial_out = eval_main(
        &bundle,
        &consts,
        &Spec {
            nodes: &[2],
            groups: partial_group,
            config: &[
                r#"<Input name="enemyPhysicalDamage" number="100"/>"#,
                r#"<Input name="enemyCritChance" number="0"/>"#,
            ],
            ..Spec::default()
        },
        &[START_NODE, node],
    )?;
    assert!((partial_out.stat("NumberOfDamagingHits") - 1.42).abs() < 0.1);
    Ok(())
}
