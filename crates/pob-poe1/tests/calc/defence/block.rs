//! Block chance, spell block, and block caps.

use serde_json::json;

use crate::{Gear, Node, Spec, TestResult, constants, data, item, run};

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
    let out = run(&spec, &[START_NODE, BLOCK_NODE])?;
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
    let out = run(&shielded, &[START_NODE, BLOCK_NODE])?;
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

#[test]
fn staff_spell_block_recovery_requires_staff_and_raises_ehp_hits() -> TestResult {
    let mut bundle = data()?;
    let staff = crate::base_json(
        "Judgement Staff",
        "Staff",
        &json!(null),
        &json!({
            "phys_min": 50, "phys_max": 100, "fire_min": 0, "fire_max": 0,
            "cold_min": 0, "cold_max": 0, "lightning_min": 0, "lightning_max": 0,
            "chaos_min": 0, "chaos_max": 0, "crit_chance_base": 6.0,
            "attack_rate_base": 1.3, "range": 13, "reload_time_base": null
        }),
    );
    bundle.bases.push(serde_json::from_value(staff)?);
    let consts = constants()?;
    let mastery = Node(
        2,
        "StaffMastery",
        "notable",
        &[
            "+1000 to maximum Life",
            "+82 to maximum Energy Shield",
            "+50% Chance to Block Spell Damage",
            "Recover 50 Energy Shield when you Block Spell Damage",
            "Recover 2% of Energy Shield when you Block Spell Damage while wielding a Staff",
        ],
    );
    let nodes = [START_NODE, mastery];
    let spell_cfg = &[r#"<Input name="enemyDamageType" string="Spell"/>"#];
    let unarmed = eval_main(
        &bundle,
        &consts,
        &Spec {
            nodes: &[2],
            config: spell_cfg,
            ..Spec::default()
        },
        &nodes,
    )?;
    // Without a staff: flat 50 only.
    assert_eq!(unarmed.stat("EnergyShieldOnSpellBlock"), 50.0);

    let staff_gear = [Gear {
        slot: "Weapon 1",
        text: item("Judgement Staff", &["Quality: 0"]),
    }];
    let with_staff = eval_main(
        &bundle,
        &consts,
        &Spec {
            gear: &staff_gear,
            nodes: &[2],
            config: spell_cfg,
            ..Spec::default()
        },
        &nodes,
    )?;
    // With a staff and 82 ES: 50 + round(82 * 0.02) = 52.
    assert_eq!(with_staff.stat("EnergyShieldOnSpellBlock"), 52.0);
    assert!(
        with_staff.stat("NumberOfMitigatedDamagingHits")
            > unarmed.stat("NumberOfMitigatedDamagingHits")
    );
    let no_gain = eval_main(
        &bundle,
        &consts,
        &Spec {
            gear: &staff_gear,
            nodes: &[2],
            config: &[
                r#"<Input name="enemyDamageType" string="Spell"/>"#,
                r#"<Input name="DisableEHPGainOnBlock" boolean="true"/>"#,
            ],
            ..Spec::default()
        },
        &nodes,
    )?;
    assert!(
        with_staff.stat("NumberOfMitigatedDamagingHits")
            > no_gain.stat("NumberOfMitigatedDamagingHits")
    );
    Ok(())
}

#[test]
fn a_shield_can_have_no_chance_to_block() -> TestResult {
    let block = |line: &str| {
        let gear = [Gear {
            slot: "Weapon 2",
            text: item("Buckler", &["Quality: 0", line]),
        }];
        let spec = Spec {
            gear: &gear,
            ..Spec::default()
        };
        run(&spec, &[START_NODE]).map(|out| out.stat("BlockChance"))
    };
    assert_eq!(block("")?, 20.0);
    assert_eq!(block("No Chance to Block")?, 0.0);
    Ok(())
}
