//! Focused regression tests for socketed jewels, cluster jewel subgraphs, `MainSkill`
//! level fallback & elemental `KeywordFlags`, and `PoE` 1 ailments / `Impale` / `CombinedDPS`.

use pob_core::mod_db::KeywordFlags;
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::calculate_build_with_constants;
use serde_json::json;

use crate::{
    Gear, Node, START, Spec, TestResult, base_json, build_xml, constants, data, item,
    run_with_constants, tree,
};

const START_NODE: Node = Node(START, "Marauder", "class_start", &[]);

#[test]
fn socketed_jewel_and_cluster_jewel_subgraph_apply_only_allocated_nodes() -> TestResult {
    let mut bundle = data()?;
    for base in [
        "Large Cluster Jewel",
        "Medium Cluster Jewel",
        "Crimson Jewel",
    ] {
        bundle.bases.push(serde_json::from_value(base_json(
            base,
            "Jewel",
            &serde_json::Value::Null,
            &serde_json::Value::Null,
        ))?);
    }
    let bundle: GameDataBundle = serde_json::from_value(serde_json::to_value(&bundle)?)?;
    // Outer 7960 -> 0x10020 (65568): Deep Cuts (65574), small (65568), child 29712, Fettle
    // (65558). Leave Smite the Weak (65578) and jewel 2001 unallocated.
    let tree_nodes = [
        START_NODE,
        Node(7960, "Outer Socket", "jewel_socket", &[]),
        Node(29712, "Medium Socket", "jewel_socket", &[]),
        Node(2000, "Alloc Socket", "jewel_socket", &[]),
        Node(2001, "Unalloc Socket", "jewel_socket", &[]),
        Node(3000, "Deep Cuts", "notable", &["+25 to maximum Life"]),
        Node(3001, "Smite the Weak", "notable", &["+999 to maximum Mana"]),
        Node(3002, "Fettle", "notable", &["+30 to maximum Life"]),
    ];
    let gear = [
        Gear {
            slot: "Jewel 7960",
            text: item(
                "Large Cluster Jewel",
                &[
                    "Adds 8 Passive Skills",
                    "2 Added Passive Skills are Jewel Sockets",
                    "Added Small Passive Skills grant: +10 to Strength",
                    "Added Small Passive Skills have 20% increased Effect",
                    "1 Added Passive Skill is Deep Cuts",
                    "1 Added Passive Skill is Smite the Weak",
                ],
            ),
        },
        Gear {
            slot: "Jewel 29712",
            text: item(
                "Medium Cluster Jewel",
                &[
                    "Adds 4 Passive Skills",
                    "Added Small Passive Skills grant: +10 to Dexterity",
                    "1 Added Passive Skill is Fettle",
                ],
            ),
        },
        Gear {
            slot: "Jewel 2000",
            text: item("Crimson Jewel", &["+15 to Intelligence"]),
        },
        Gear {
            slot: "Jewel 2001",
            text: item("Crimson Jewel", &["+500 to Intelligence"]),
        },
    ];
    // Medium 29712 -> subgraph 65552; Fettle = 65558, small = 65552.
    let spec = Spec {
        nodes: &[7960, 65568, 65574, 29712, 65552, 65558, 2000],
        gear: &gear,
        tree_xml: r#"<Sockets><Socket nodeId="7960" itemId="1"/><Socket nodeId="29712" itemId="2"/><Socket nodeId="2000" itemId="3"/><Socket nodeId="2001" itemId="4"/></Sockets>"#,
        ..Spec::default()
    };
    let plain = run_with_constants(&Spec::default(), &[START_NODE])?;
    let out = calculate_build_with_constants(
        &build_xml(&spec)?,
        &tree(&tree_nodes)?,
        &bundle,
        Some(&constants()?),
    )?;
    // Small passive 65568: +10 Str * 1.20 = +12 Str (+6 Life from Str).
    assert_eq!(out.stat("Str"), plain.stat("Str") + 12.0);
    // Medium small passive 65552: +10 Dex.
    assert_eq!(out.stat("Dex"), plain.stat("Dex") + 10.0);
    // Regular jewel 2000: +15 Int; unallocated 2001 (+500 Int) is ignored.
    assert_eq!(out.stat("Int"), plain.stat("Int") + 15.0);
    // Deep Cuts (+25 Life) + Fettle (+30 Life) + 6 Life from +12 Str = +61 Life.
    assert_eq!(out.stat("Life"), plain.stat("Life") + 61.0);
    // Unallocated Smite the Weak (+999 Mana) is ignored; +15 Int grants +7 Mana (floor(29/2) - 7).
    assert_eq!(out.stat("Mana"), plain.stat("Mana") + 7.0);
    Ok(())
}

pub(super) fn make_spell_skill(id: &str, elem_type: &str) -> serde_json::Value {
    json!({
        "id": id,
        "name": id,
        "is_support": false,
        "cast_time": 1.0,
        "base_effectiveness": null,
        "incremental_effectiveness": null,
        "damage_effectiveness": null,
        "skill_types": ["Spell", "Damage", elem_type],
        "require_skill_types": [],
        "add_skill_types": [],
        "exclude_skill_types": [],
        "levels": [
            {"level": 1, "level_requirement": 1, "crit_chance": 0.0,
             "damage_effectiveness": 1.0, "base_multiplier": null,
             "attack_speed_multiplier": null, "cooldown": null,
             "stored_uses": null, "cost": {}, "reservation": {}},
            {"level": 2, "level_requirement": 4, "crit_chance": 0.0,
             "damage_effectiveness": 1.0, "base_multiplier": null,
             "attack_speed_multiplier": null, "cooldown": null,
             "stored_uses": null, "cost": {}, "reservation": {}}
        ],
        "stat_sets": [{
            "label": null,
            "base_effectiveness": null,
            "incremental_effectiveness": null,
            "stat_keys": ["spell_minimum_base_fire_damage", "spell_maximum_base_fire_damage"],
            "constant_stats": [],
            "levels": [
                {"level": 1, "actor_level": null, "stat_interpolation": [1, 1],
                 "values": [10.0, 10.0]},
                {"level": 2, "actor_level": null, "stat_interpolation": [1, 1],
                 "values": [25.0, 25.0]}
            ]
        }]
    })
}

fn make_gem_def(id: &str, is_support: bool) -> serde_json::Value {
    json!({
        "id": format!("Gem{id}"),
        "name": id,
        "granted_effect_id": id,
        "secondary_granted_effect_id": null,
        "tags": [],
        "req_str": 0,
        "req_dex": 0,
        "req_int": 0,
        "natural_max_level": 20,
        "is_support": is_support
    })
}

fn keyword_test_bundle_and_constants()
-> Result<(GameDataBundle, GameConstantsBundle), Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    for (id, elem) in [("FireBolt", "Fire"), ("ColdBolt", "Cold")] {
        bundle
            .gems
            .push(serde_json::from_value(make_gem_def(id, false))?);
        bundle
            .skills
            .push(serde_json::from_value(make_spell_skill(id, elem))?);
    }

    let mut consts = constants()?;
    consts.skill_stat_map.insert(
        "support_fire_keyword_more".to_owned(),
        serde_json::from_value(json!({
            "skill_flag": null, "base": null, "value": null,
            "mult": null, "div": null, "groups": [],
            "mods": [{
                "tags": [], "flags": 0,
                "keyword_flags": KeywordFlags::FIRE.bits(),
                "name": "Damage", "mod_type": "MORE", "value": null
            }]
        }))?,
    );
    bundle
        .gems
        .push(serde_json::from_value(make_gem_def("FireKwSupport", true))?);
    bundle.skills.push(serde_json::from_value(json!({
        "id": "FireKwSupport", "name": "FireKwSupport", "is_support": true, "cast_time": null,
        "base_effectiveness": null, "incremental_effectiveness": null, "damage_effectiveness": null,
        "skill_types": [], "require_skill_types": ["Spell"], "add_skill_types": [],
        "exclude_skill_types": [],
        "levels": [
            {"level": 1, "level_requirement": 1, "crit_chance": null, "damage_effectiveness": null,
             "base_multiplier": null, "attack_speed_multiplier": null, "cooldown": null,
             "stored_uses": null, "cost": {}, "reservation": {}}
        ],
        "stat_sets": [{
            "label": null, "base_effectiveness": null, "incremental_effectiveness": null,
            "stat_keys": ["support_fire_keyword_more"], "constant_stats": [],
            "levels": [{"level": 1, "actor_level": null, "stat_interpolation": [1],
                        "values": [100.0]}]
        }]
    }))?);
    // Round-trip through JSON so `GameDataBundle`'s internal lookup indices include added entries.
    let bundle: GameDataBundle = serde_json::from_value(serde_json::to_value(&bundle)?)?;
    Ok((bundle, consts))
}

#[test]
fn main_skill_level_fallback_and_elemental_keyword_flags() -> TestResult {
    let (bundle, consts) = keyword_test_bundle_and_constants()?;
    let run_gem = |name: &str| -> Result<f64, Box<dyn std::error::Error>> {
        // Request level="20" (only levels 1-2 exist) -> must fall back to level 2 (25 base).
        let group = format!(
            "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
             <Gem nameSpec=\"{name}\" level=\"20\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
             <Gem nameSpec=\"FireKwSupport\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
             </Skill>"
        );
        let spec = Spec {
            groups: &group,
            config: &[r#"<Input name="enemyFireResist" number="0"/>"#],
            ..Spec::default()
        };
        Ok(calculate_build_with_constants(
            &build_xml(&spec)?,
            &tree(&[START_NODE])?,
            &bundle,
            Some(&consts),
        )?
        .stat("FireHitAverage"))
    };

    // ColdBolt lacks KeywordFlags::FIRE: gets level 2 fallback (25) without the 100% MORE bonus.
    assert_eq!(run_gem("ColdBolt")?, 25.0);
    // FireBolt carries KeywordFlags::FIRE: gets level 2 fallback (25) * 2.0 = 50.
    assert_eq!(run_gem("FireBolt")?, 50.0);
    Ok(())
}

#[test]
fn ailments_and_impale_compute_ignite_bleed_poison_impale_and_combined_dps() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &[
                "Quality: 0",
                "Adds 90 to 80 Physical Damage",
                "Adds 100 to 100 Fire Damage",
            ],
        ),
    }];
    let node = Node(
        2,
        "AilmentMaster",
        "notable",
        &[
            "Hits can't be Evaded",
            "Never deal Critical Strikes",
            "Your Hits always Ignite",
            "100% chance to cause Bleeding on Hit",
            "100% chance to Poison on Hit",
            "100% chance to Impale Enemies on Hit",
        ],
    );
    let spec = Spec {
        gear: &gear,
        skill: true,
        nodes: &[2],
        config: &[
            r#"<Input name="enemyFireResist" number="0"/>"#,
            r#"<Input name="enemyChaosResist" number="0"/>"#,
            r#"<Input name="enemyArmour" number="0"/>"#,
        ],
        ..Spec::default()
    };
    let out = run_with_constants(&spec, &[START_NODE, node])?;
    // Base weapon: 100 phys + 100 fire, 1.5 aps, Resolute Technique (100% hit, 0% crit).
    // Strength grants +6% increased Melee Physical Damage -> PhysicalHitAverage = 106,
    // while DoT ailments (ModFlags::DOT | ModFlags::AILMENT) scale off base 100 physical.
    let phys_avg = out.stat("PhysicalHitAverage");
    let fire_avg = out.stat("FireHitAverage");
    assert_eq!(phys_avg, 106.0);
    assert_eq!(fire_avg, 100.0);
    assert_eq!(out.stat("Speed"), 1.5);
    let total_dps = out.stat("TotalDPS");
    assert_eq!(total_dps, (phys_avg + fire_avg) * 1.5);

    // Ignite: 90% of fire hit per second = 90.0 DPS.
    assert!((out.stat("IgniteDPS") - 90.0).abs() < 1e-6);
    // Bleed (1 max stack): 70% of 100 base phys per second = 70.0 DPS.
    assert!((out.stat("BleedDPS") - 70.0).abs() < 1e-6);
    // Poison: 30% of 100 base phys/s = 30; 2s * 1.5 aps = 3 stacks => 90 TotalPoisonDPS.
    assert!((out.stat("PoisonDPS") - 30.0).abs() < 1e-6);
    assert!((out.stat("TotalPoisonDPS") - 90.0).abs() < 1e-6);
    // Impale: 5 max stacks * 10% stored raw phys (106) * 1.5 aps = 79.5 DPS.
    assert!((out.stat("ImpaleDPS") - phys_avg * 0.5 * 1.5).abs() < 1e-6);
    // CombinedDPS = TotalDPS + ImpaleDPS + IgniteDPS + BleedDPS + TotalPoisonDPS.
    let expected_combined = total_dps
        + out.stat("ImpaleDPS")
        + out.stat("IgniteDPS")
        + out.stat("BleedDPS")
        + out.stat("TotalPoisonDPS");
    assert!((out.stat("CombinedDPS") - expected_combined).abs() < 1e-6);
    Ok(())
}

#[test]
fn p1_3_24_and_3_26_main_skill_resolve_and_full_dps_multi_skill_count() -> TestResult {
    let (bundle, consts) = keyword_test_bundle_and_constants()?;
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &["Quality: 0", "Adds 90 to 80 Physical Damage"],
        ),
    }];
    let nodes = [
        START_NODE,
        Node(
            2,
            "RT",
            "keystone",
            &["Hits can't be Evaded", "Never deal Critical Strikes"],
        ),
    ];
    // Disabled main group (group 1) still resolves; group 2 contributes to FullDPS.
    let disabled_main = "<Skill enabled=\"false\" mainActiveSkill=\"1\" includeInFullDPS=\"false\" slot=\"Weapon 1\">\
                         <Gem nameSpec=\"TestStrike\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
                         </Skill>\
                         <Skill enabled=\"true\" mainActiveSkill=\"1\" includeInFullDPS=\"true\" slot=\"\">\
                         <Gem nameSpec=\"FireBolt\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"3\"/>\
                         <Gem nameSpec=\"ColdBolt\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"2\"/>\
                         </Skill>";
    let out = calculate_build_with_constants(
        &build_xml(&Spec {
            gear: &gear,
            nodes: &[2],
            groups: disabled_main,
            config: &[r#"<Input name="enemyFireResist" number="0"/>"#],
            ..Spec::default()
        })?,
        &tree(&nodes)?,
        &bundle,
        Some(&consts),
    )?;
    // TestStrike (106 * 1.5 = 159) resolves even when group 1 is disabled.
    assert_eq!(out.stat("TotalDPS"), 159.0);
    // FullDPS evaluates BOTH FireBolt (10 * 3 = 30) and ColdBolt (10 * 2 = 20) = 50.
    assert_eq!(out.stat("FullDPS"), 50.0);

    // Main group with no gems still computes FullDPS from group 2, and OOB mainSocketGroup
    // clamps.
    let empty_main = "<Skill enabled=\"true\" mainActiveSkill=\"1\" includeInFullDPS=\"false\" slot=\"\"/>\
                      <Skill enabled=\"true\" mainActiveSkill=\"1\" includeInFullDPS=\"true\" slot=\"\">\
                      <Gem nameSpec=\"FireBolt\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"4\"/>\
                      </Skill>";
    let empty_doc = build_xml(&Spec {
        groups: empty_main,
        config: &[r#"<Input name="enemyFireResist" number="0"/>"#],
        ..Spec::default()
    })?;
    let empty_out =
        calculate_build_with_constants(&empty_doc, &tree(&nodes)?, &bundle, Some(&consts))?;
    assert_eq!(empty_out.stat("TotalDPS"), 0.0);
    assert_eq!(empty_out.stat("FullDPS"), 40.0);

    let mut oob_doc = empty_doc;
    oob_doc.meta.main_socket_group = 99;
    let oob_out = calculate_build_with_constants(&oob_doc, &tree(&nodes)?, &bundle, Some(&consts))?;
    assert_eq!(oob_out.stat("TotalDPS"), 10.0);
    assert_eq!(oob_out.stat("FullDPS"), 40.0);
    Ok(())
}
