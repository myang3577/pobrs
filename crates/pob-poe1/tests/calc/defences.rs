//! Item defences, resistances, and defensive keystones.

use std::fmt::Write;

use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::Poe1CalcOutput;
use serde_json::{Value, json};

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
const WARD: Node = Node(2, "Ward", "notable", &["+100 to Ward"]);
pub(super) const ENERGY_SHIELD: Node =
    Node(2, "ES", "notable", &["+1000 to maximum Energy Shield"]);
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

/// Calculates `spec` with player modifiers that test auras grant. Each entry is a mod name, mod
/// type, and value.
pub(super) fn run_with_mods(
    mut bundle: GameDataBundle,
    mods: &[(&str, &str, Value)],
    spec: &Spec<'_>,
    nodes: &[Node],
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let mut consts = constants()?;
    let mut groups = spec.groups.to_owned();
    for (i, (name, mod_type, value)) in mods.iter().enumerate() {
        let id = format!("TestAura{i}");
        add_flag_aura(
            &mut bundle,
            &mut consts,
            &id,
            &format!("test_stat_{i}"),
            name,
            mod_type,
            value.clone(),
        )?;
        write!(
            groups,
            "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
             <Gem nameSpec=\"{id}\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\" \
             enableGlobal1=\"true\"/></Skill>"
        )?;
    }
    eval_main(
        &bundle,
        &consts,
        &Spec {
            groups: &groups,
            ..*spec
        },
        nodes,
    )
}

pub(super) fn with_mods(
    mods: &[(&str, &str, Value)],
    config: &[&str],
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let spec = Spec {
        config,
        ..Spec::default()
    };
    run_with_mods(data()?, mods, &spec, &[START_NODE])
}

fn assert_close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-9,
        "expected {expected}, got {actual}"
    );
}

#[test]
fn review7_full_life_loss_prevention_keeps_the_pools_out_of_the_output() -> TestResult {
    let out = with_mods(&[("LifeLossPrevented", "BASE", json!(100.0))], &[])?;
    assert!(!out.stats.contains_key("LifeHitPool"));
    assert!(!out.stats.contains_key("PhysicalTotalHitPool"));
    assert!(!out.stats.contains_key("sharedMoMHitPool"));
    for (name, value) in &out.stats {
        assert!(value.is_finite(), "{name} is not finite");
    }
    Ok(())
}

#[test]
fn review7_ward_bypass_is_clamped() -> TestResult {
    let run_ward = |bypass: f64| {
        let spec = Spec {
            nodes: &[2],
            ..Spec::default()
        };
        run_with_mods(
            data()?,
            &[("WardBypass", "BASE", json!(bypass))],
            &spec,
            &[START_NODE, WARD],
        )
    };
    let none = run_ward(0.0)?;
    assert_eq!(none.stat("Ward"), 100.0);
    let full = run_ward(100.0)?;
    let over = run_ward(150.0)?;
    // Ward gives nothing against damage that bypasses it fully.
    assert_close(
        over.stat("PhysicalTotalHitPool"),
        full.stat("PhysicalTotalHitPool"),
    );
    assert!(full.stat("PhysicalTotalHitPool").is_finite());
    assert_eq!(
        none.stat("PhysicalTotalHitPool") - full.stat("PhysicalTotalHitPool"),
        100.0
    );
    Ok(())
}

#[test]
fn review7_zero_damage_never_stuns() -> TestResult {
    let no_damage = [
        r#"<Input name="enemyIsBoss" string="None"/>"#,
        r#"<Input name="enemyPhysicalDamage" number="0"/>"#,
    ];
    let mods = [
        ("StunThresholdBasedOnManaInsteadOfLife", "FLAG", json!(true)),
        ("StunThresholdManaPercent", "BASE", json!(0.0)),
    ];
    let out = with_mods(&mods, &no_damage)?;
    assert_eq!(out.stat("StunThreshold"), 0.0);
    assert_eq!(out.stat("totalTakenHit"), 0.0);
    assert_eq!(out.stat("SelfStunChance"), 0.0);
    let hit = with_mods(&mods, &[r#"<Input name="enemyIsBoss" string="None"/>"#])?;
    assert!(hit.stat("totalTakenHit") > 0.0);
    assert_eq!(hit.stat("SelfStunChance"), 100.0);
    Ok(())
}

#[test]
fn review7_reflected_damage_taken_uses_the_upstream_names() -> TestResult {
    let all = with_mods(&[("ReflectedDamageTaken", "INC", json!(50.0))], &[])?;
    for kind in ["Physical", "Fire", "Chaos"] {
        assert_close(all.stat(&format!("{kind}TakenReflect")), 1.5);
    }
    let fire = with_mods(&[("FireReflectedDamageTaken", "INC", json!(-100.0))], &[])?;
    assert_eq!(fire.stat("FireTakenReflect"), 0.0);
    assert_eq!(fire.stat("ColdTakenReflect"), 1.0);
    let elemental = with_mods(
        &[("ElementalReflectedDamageTaken", "MORE", json!(-50.0))],
        &[],
    )?;
    assert_close(elemental.stat("LightningTakenReflect"), 0.5);
    assert_eq!(elemental.stat("PhysicalTakenReflect"), 1.0);
    Ok(())
}

#[test]
fn review7_damage_over_time_has_no_hit_stats() -> TestResult {
    let config = |kind: &'static str| {
        [
            format!(r#"<Input name="enemyDamageType" string="{kind}"/>"#),
            r#"<Input name="enemyFirePen" number="10"/>"#.to_owned(),
            r#"<Input name="enemyPhysicalOverwhelm" number="20"/>"#.to_owned(),
        ]
    };
    let run_kind = |kind: &'static str| {
        let inputs = config(kind);
        let refs: Vec<&str> = inputs.iter().map(String::as_str).collect();
        with_mods(&[], &refs)
    };
    let hit = run_kind("Melee")?;
    assert_eq!(hit.stat("FireEnemyPen"), 10.0);
    assert_eq!(hit.stat("PhysicalEnemyOverwhelm"), 20.0);
    assert!(hit.stat("totalEnemyDamageIn") > 0.0);
    assert!(hit.stats.contains_key("EnemyCritChance"));

    let dot = run_kind("DamageOverTime")?;
    for kind in ["Physical", "Lightning", "Cold", "Fire", "Chaos"] {
        assert_eq!(dot.stat(&format!("{kind}EnemyPen")), 0.0);
        assert_eq!(dot.stat(&format!("{kind}EnemyOverwhelm")), 0.0);
        assert_eq!(dot.stat(&format!("{kind}EnemyDamage")), 0.0);
        assert!(dot.stats.contains_key(&format!("{kind}EnemyDamageMult")));
    }
    assert_eq!(dot.stat("totalEnemyDamageIn"), 0.0);
    assert_eq!(dot.stat("totalEnemyDamage"), 0.0);
    assert_eq!(dot.stat("totalTakenHit"), 0.0);
    assert_eq!(dot.stat("SelfStunChance"), 0.0);
    assert!(!dot.stats.contains_key("EnemyCritChance"));
    assert!(!dot.stats.contains_key("EnemyCritEffect"));
    Ok(())
}

#[test]
fn review7_flat_damage_taken_uses_the_typed_spell_projectile_name() -> TestResult {
    let mods = [("FireDamageTakenFromSpellProjectiles", "BASE", json!(-10.0))];
    let config = |kind: &'static str| format!(r#"<Input name="enemyDamageType" string="{kind}"/>"#);
    let projectile = config("SpellProjectile");
    let out = with_mods(&mods, &[&projectile])?;
    assert_eq!(out.stat("FiretakenFlat"), -10.0);
    assert_eq!(out.stat("ColdtakenFlat"), 0.0);
    let average = config("Average");
    let out = with_mods(&mods, &[&average])?;
    assert_eq!(out.stat("FiretakenFlat"), -2.5);
    Ok(())
}

#[test]
fn review7_energy_shield_bypass_override_counts_as_bypass() -> TestResult {
    let plain = with_mods(&[], &[])?;
    assert_eq!(plain.flags.get("AnyBypass"), Some(&false));
    let out = with_mods(
        &[("PhysicalEnergyShieldBypass", "OVERRIDE", json!(50.0))],
        &[],
    )?;
    assert_eq!(out.flags.get("AnyBypass"), Some(&true));
    assert_eq!(out.stat("PhysicalEnergyShieldBypass"), 50.0);
    Ok(())
}
