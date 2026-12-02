//! Item defences, resistances, and defensive keystones.

use serde_json::json;

use super::wave4_defence_cluster_fixes::{add_flag_aura, eval_main};
use crate::{Gear, Node, START, Spec, TestResult, constants, data, item, run};

const START_NODE: Node = Node(START, "Marauder", "class_start", &[]);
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
fn p1_3_18_spell_projectile_block_and_spell_block_is_block() -> TestResult {
    let mut bundle = data()?;
    let mut consts = constants()?;
    add_flag_aura(
        &mut bundle,
        &mut consts,
        "ProjSpellBlockAura",
        "proj_spell_block",
        "ProjectileSpellBlockChance",
        "BASE",
        json!(10.0),
    )?;
    add_flag_aura(
        &mut bundle,
        &mut consts,
        "SpellBlockIncAura",
        "spell_block_inc",
        "SpellBlockChance",
        "INC",
        json!(50.0),
    )?;
    add_flag_aura(
        &mut bundle,
        &mut consts,
        "SpellBlockIsBlockAura",
        "spell_block_is_block",
        "SpellBlockChanceIsBlockChance",
        "FLAG",
        json!(true),
    )?;
    let node = Node(
        2,
        "BlockNode",
        "notable",
        &[
            "+20% Chance to Block Spell Damage",
            "+10% Chance to Block Attack Damage",
        ],
    );
    let group1 = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                  <Gem nameSpec=\"ProjSpellBlockAura\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\" enableGlobal1=\"true\"/>\
                  <Gem nameSpec=\"SpellBlockIncAura\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\" enableGlobal1=\"true\"/>\
                  </Skill>";
    let out = eval_main(
        &bundle,
        &consts,
        &Spec {
            nodes: &[2],
            groups: group1,
            ..Spec::default()
        },
        &[START_NODE, node],
    )?;
    assert_eq!(out.stat("SpellProjectileBlockChance"), 35.0);

    let gear = [Gear {
        slot: "Weapon 2",
        text: item("Buckler", &["Quality: 0"]),
    }];
    let group2 = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                  <Gem nameSpec=\"SpellBlockIsBlockAura\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\" enableGlobal1=\"true\"/>\
                  </Skill>";
    let mirror_out = eval_main(
        &bundle,
        &consts,
        &Spec {
            gear: &gear,
            nodes: &[2],
            groups: group2,
            ..Spec::default()
        },
        &[
            START_NODE,
            Node(
                2,
                "BlockNode",
                "notable",
                &["+10% Chance to Block Attack Damage"],
            ),
        ],
    )?;
    assert_eq!(mirror_out.stat("BlockChance"), 30.0);
    assert_eq!(mirror_out.stat("SpellProjectileBlockChance"), 30.0);
    Ok(())
}
