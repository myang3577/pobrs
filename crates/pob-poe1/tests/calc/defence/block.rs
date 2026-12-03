//! Block chance, spell block, and block caps.

use serde_json::json;

use crate::{Gear, Node, Spec, TestResult, constants, data, item, run_with_constants};

use crate::calc::fixtures::{START_NODE, add_flag_aura, eval_main};

const BLOCK_NODE: Node = Node(
    2,
    "Block",
    "normal",
    &[
        "+60% Chance to Block Attack Damage",
        "+30% to maximum Chance to Block Attack Damage",
    ],
);

#[test]
fn block_is_capped_and_reports_the_overcap() -> TestResult {
    let spec = Spec {
        nodes: &[2],
        ..Spec::default()
    };
    let out = run_with_constants(&spec, &[START_NODE, BLOCK_NODE])?;
    assert_eq!(out.stat("BlockChanceMax"), 90.0);
    assert_eq!(out.stat("BlockChance"), 60.0);
    assert_eq!(out.stat("BlockChanceOverCap"), 0.0);
    let gear = [Gear {
        slot: "Weapon 2",
        text: item("Buckler", &["Quality: 0"]),
    }];
    let shielded = Spec {
        gear: &gear,
        nodes: &[2],
        config: &[],
        ..Spec::default()
    };
    let out = run_with_constants(&shielded, &[START_NODE, BLOCK_NODE])?;
    assert_eq!(out.stat("BlockChance"), 80.0);
    assert_eq!(out.stat("SpellBlockChanceMax"), 75.0);
    Ok(())
}

#[test]
fn spell_projectile_block_and_spell_block_is_block() -> TestResult {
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

#[test]
fn spell_block_scales_with_attack_block_chance() -> TestResult {
    let nodes = [
        START_NODE,
        Node(
            2,
            "Block",
            "notable",
            &["+30% Chance to Block Attack Damage"],
        ),
        Node(
            3,
            "Mastery",
            "notable",
            &["+1% Chance to Block Spell Damage per 5% Chance to Block Attack Damage"],
        ),
    ];
    let spec = Spec {
        nodes: &[2, 3],
        ..Spec::default()
    };
    let out = crate::calc::fixtures::run_with_mods(data()?, &[], &spec, &nodes)?;
    assert_eq!(out.stat("BlockChance"), 30.0);
    assert_eq!(out.stat("SpellBlockChance"), 6.0);
    Ok(())
}

#[test]
fn spell_block_per_attack_block_survives_cannot_block_attacks() -> TestResult {
    let nodes = [
        START_NODE,
        Node(
            2,
            "Block",
            "notable",
            &[
                "+30% Chance to Block Attack Damage",
                "Cannot Block Attack Damage",
                "+1% Chance to Block Spell Damage per 5% Chance to Block Attack Damage",
            ],
        ),
    ];
    let spec = Spec {
        nodes: &[2],
        ..Spec::default()
    };
    let out = crate::calc::fixtures::run_with_mods(data()?, &[], &spec, &nodes)?;
    assert_eq!(out.stat("BlockChance"), 0.0);
    assert_eq!(out.stat("SpellBlockChance"), 6.0);
    Ok(())
}
