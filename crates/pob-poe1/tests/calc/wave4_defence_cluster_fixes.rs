//! Regression tests for `rev-phase4-wave4` `PoE` 1 P0 fixes `3.1`-`3.4`, `3.9`, and `3.11`.

use pob_core::mod_db::ModType;
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::{Poe1CalcOutput, calculate_build_with_constants};
use pob_poe1::mod_parser::parse_mod;
use serde_json::{Value, json};

use super::wave3::buffs::{SkillSpec, add_skill, mapping_entry};
use crate::{
    Gear, Node, START, Spec, TestResult, base_json, build_xml, constants, data, item,
    run_with_constants, tree,
};

pub(super) fn add_flag_aura(
    bundle: &mut GameDataBundle,
    consts: &mut GameConstantsBundle,
    id: &str,
    stat_key: &str,
    mod_name: &str,
    mod_type: &str,
    mod_val: Value,
) -> TestResult {
    let aura_tags = json!([{"type": "GlobalEffect", "effectType": "Aura"}]);
    consts.skill_stat_map.insert(
        stat_key.to_owned(),
        mapping_entry(mod_name, mod_type, &mod_val, 0, &aura_tags)?,
    );
    add_skill(
        bundle,
        &SkillSpec {
            id,
            is_support: false,
            types: &["Aura", "Spell"],
            req: &[],
            add: &[],
            excl: &[],
            stat_key,
            vals: [1.0, 1.0],
            mod_name,
            mod_type,
            mod_val,
            kw_flags: 0,
            tags: aura_tags,
        },
    )?;
    Ok(())
}

pub(super) fn eval_main(
    bundle: &GameDataBundle,
    consts: &GameConstantsBundle,
    spec: &Spec<'_>,
    nodes: &[Node],
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let bundle: GameDataBundle = serde_json::from_value(serde_json::to_value(bundle)?)?;
    Ok(calculate_build_with_constants(
        &build_xml(spec)?,
        &tree(nodes)?,
        &bundle,
        Some(consts),
    )?)
}

#[test]
fn p0_3_1_energy_shield_recovery_cap_clamped_by_energy_shield() -> TestResult {
    let start = Node(START, "Marauder", "class_start", &[]);
    let gear = [Gear {
        slot: "Body Armour",
        text: item("Plate Vest", &[]),
    }];
    let high_armour = Node(
        2,
        "DivineShield",
        "keystone",
        &[
            "Cannot recover Energy Shield to above Armour",
            "+1000 to Armour",
            "+200 to maximum Energy Shield",
        ],
    );
    let out = run_with_constants(
        &Spec {
            gear: &gear,
            nodes: &[2],
            ..Spec::default()
        },
        &[start, high_armour],
    )?;
    assert_eq!(out.stat("Armour"), 1100.0);
    assert_eq!(out.stat("EnergyShield"), 202.0);
    assert_eq!(out.stat("EnergyShieldRecoveryCap"), 202.0);

    let low_armour = Node(
        3,
        "DivineShieldLow",
        "keystone",
        &[
            "Cannot recover Energy Shield to above Armour",
            "+200 to maximum Energy Shield",
        ],
    );
    let capped = run_with_constants(
        &Spec {
            gear: &gear,
            nodes: &[3],
            ..Spec::default()
        },
        &[Node(START, "Marauder", "class_start", &[]), low_armour],
    )?;
    assert_eq!(capped.stat("EnergyShieldRecoveryCap"), 100.0);
    Ok(())
}

#[test]
fn p0_3_2_enemy_penetration_is_not_granted_to_player() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &["Quality: 0", "Adds 100 to 100 Fire Damage"],
        ),
    }];
    let rt = Node(2, "RT", "keystone", &["Hits can't be Evaded"]);
    let out = run_with_constants(
        &Spec {
            gear: &gear,
            skill: true,
            nodes: &[2],
            config: &[
                r#"<Input name="enemyFireResist" number="50"/>"#,
                r#"<Input name="enemyFirePen" number="20"/>"#,
            ],
            ..Spec::default()
        },
        &[Node(START, "Marauder", "class_start", &[]), rt],
    )?;
    assert!((out.stat("FireHitAverage") - 50.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn p0_3_3_spell_dodge_chance_max_is_seeded_to_75() -> TestResult {
    let eval_spell_dodge = |amount: f64| -> Result<f64, Box<dyn std::error::Error>> {
        let mut bundle = data()?;
        let mut consts = constants()?;
        add_flag_aura(
            &mut bundle,
            &mut consts,
            "SpellDodgeAura",
            "spell_dodge_chance_+%",
            "SpellDodgeChance",
            "BASE",
            json!(amount),
        )?;
        let group = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                     <Gem nameSpec=\"SpellDodgeAura\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\" enableGlobal1=\"true\"/>\
                     </Skill>";
        let out = eval_main(
            &bundle,
            &consts,
            &Spec {
                groups: group,
                ..Spec::default()
            },
            &[Node(START, "Marauder", "class_start", &[])],
        )?;
        Ok(out.stat("SpellDodgeChance"))
    };
    assert_eq!(eval_spell_dodge(30.0)?, 30.0);
    assert_eq!(eval_spell_dodge(90.0)?, 75.0);
    Ok(())
}

#[test]
fn p0_3_4_cluster_descriptors_do_not_leak_phantom_mods_or_adorned_scale() -> TestResult {
    let mut bundle = data()?;
    for base in ["Large Cluster Jewel", "Crimson Jewel"] {
        bundle.bases.push(serde_json::from_value(base_json(
            base,
            "Jewel",
            &Value::Null,
            &Value::Null,
        ))?);
    }
    let adorned = "Rarity: UNIQUE\nThe Adorned\nCrimson Jewel\n\
         50% increased Effect of Jewel Socket Passive Skills containing Corrupted Magic Jewels";
    let cluster = "Rarity: MAGIC\nTest Cluster\nLarge Cluster Jewel\nImplicits: 1\n\
         +10 to Intelligence\nAdds 8 Passive Skills\n\
         Added Small Passive Skills grant: +10 to Strength\n\
         Added Small Passive Skills also grant: Adds 50 to 50 Fire Damage to Attacks\n\
         1 Added Passive Skill is Flow of Life\n\
         1 Added Passive Skill is Powerful Ward\nCorrupted";
    let gear = [
        Gear {
            slot: "Jewel 20",
            text: adorned.to_owned(),
        },
        Gear {
            slot: "Jewel 7960",
            text: cluster.to_owned(),
        },
        Gear {
            slot: "Weapon 1",
            text: item("Rusted Sword", &["Quality: 0"]),
        },
    ];
    let tree_nodes = [
        Node(START, "Marauder", "class_start", &[]),
        Node(20, "Adorned Socket", "jewel_socket", &[]),
        Node(7960, "Outer Socket", "jewel_socket", &[]),
        Node(3000, "Flow of Life", "notable", &["+20 to maximum Life"]),
        Node(3001, "Powerful Ward", "notable", &["+20 to Ward"]),
    ];
    let plain = run_with_constants(
        &Spec {
            gear: &gear[2..3],
            skill: true,
            ..Spec::default()
        },
        &tree_nodes,
    )?;
    let out = eval_main(
        &bundle,
        &constants()?,
        &Spec {
            gear: &gear,
            skill: true,
            nodes: &[20, 7960],
            tree_xml: r#"<Sockets><Socket nodeId="20" itemId="1"/><Socket nodeId="7960" itemId="2"/></Sockets>"#,
            ..Spec::default()
        },
        &tree_nodes,
    )?;
    assert_eq!(out.stat("Str"), plain.stat("Str"));
    assert_eq!(out.stat("Life"), plain.stat("Life"));
    assert_eq!(out.stat("Ward"), 0.0);
    assert_eq!(out.stat("FireHitAverage"), 0.0);
    assert_eq!(out.stat("Int"), plain.stat("Int") + 10.0);
    Ok(())
}

#[test]
fn p0_3_9_double_and_triple_damage_parse_cleanly() {
    for (line, expected_name, expected_val) in [
        (
            "10% chance to deal Double Damage",
            "DoubleDamageChance",
            10.0,
        ),
        ("5% chance to deal Triple Damage", "TripleDamageChance", 5.0),
    ] {
        let parsed = parse_mod(line);
        assert!(parsed.is_complete());
        assert_eq!(parsed.mods.len(), 1);
        assert_eq!(parsed.mods[0].name, expected_name);
        assert_eq!(parsed.mods[0].mod_type, ModType::Base);
        assert_eq!(parsed.mods[0].value.as_number(), Some(expected_val));
    }
}

#[test]
fn p0_3_11_no_crit_multiplier_and_crit_multiplier_override() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0"]),
    }];
    let eo = Node(
        2,
        "ElementalOverload",
        "keystone",
        &[
            "+100% to Critical Strike Multiplier",
            "Your Critical Strikes do not deal extra Damage",
        ],
    );
    let out = run_with_constants(
        &Spec {
            gear: &gear,
            skill: true,
            nodes: &[2],
            ..Spec::default()
        },
        &[Node(START, "Marauder", "class_start", &[]), eo],
    )?;
    assert_eq!(out.stat("CritMultiplier"), 1.0);

    let mut bundle = data()?;
    let mut consts = constants()?;
    add_flag_aura(
        &mut bundle,
        &mut consts,
        "CritOverrideAura",
        "crit_multi_override",
        "CritMultiplier",
        "OVERRIDE",
        json!(300.0),
    )?;
    let group = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                 <Gem nameSpec=\"CritOverrideAura\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\" enableGlobal1=\"true\"/>\
                 </Skill>";
    let overridden = eval_main(
        &bundle,
        &consts,
        &Spec {
            gear: &gear,
            skill: true,
            groups: group,
            ..Spec::default()
        },
        &[Node(START, "Marauder", "class_start", &[])],
    )?;
    assert_eq!(overridden.stat("CritMultiplier"), 3.0);
    Ok(())
}

#[test]
fn p1_3_12_cluster_and_adorned_use_scale_add_list_precision() -> TestResult {
    let mut bundle = data()?;
    for base in ["Small Cluster Jewel", "Crimson Jewel"] {
        bundle.bases.push(serde_json::from_value(base_json(
            base,
            "Jewel",
            &Value::Null,
            &Value::Null,
        ))?);
    }
    let mut consts = constants()?;
    let mut val = serde_json::to_value(&consts)?;
    val["high_precision_mods"]
        .as_array_mut()
        .ok_or("missing high_precision_mods")?
        .push(json!({"name": "LifeRegen", "mod_type": "BASE", "precision": 1}));
    consts = serde_json::from_value(val)?;
    let adorned = "Rarity: UNIQUE\nThe Adorned\nCrimson Jewel\n\
                   50% increased Effect of Jewel Socket Passive Skills containing Corrupted Magic Jewels";
    let magic = "Rarity: MAGIC\nRegen Jewel\nCrimson Jewel\n\
                 Regenerate 1.5 Life per second\nRegenerate 1.5 Life per second\nCorrupted";
    let cluster = "Rarity: MAGIC\nSmall Cluster\nSmall Cluster Jewel\nAdds 2 Passive Skills\n\
                   Added Small Passive Skills grant: Regenerate 2 Life per second\n\
                   Added Small Passive Skills have 35% increased Effect";
    let gear = [
        Gear {
            slot: "Jewel 20",
            text: adorned.to_owned(),
        },
        Gear {
            slot: "Jewel 21",
            text: magic.to_owned(),
        },
        Gear {
            slot: "Jewel 7960",
            text: cluster.to_owned(),
        },
    ];
    let tree_nodes = [
        Node(START, "Marauder", "class_start", &[]),
        Node(20, "Adorned Socket", "jewel_socket", &[]),
        Node(21, "Magic Socket", "jewel_socket", &[]),
        Node(7960, "Outer Socket", "jewel_socket", &[]),
    ];
    // Outer 7960 -> Small (size 0): subgraph 0x10000 = 65536; small node 0 = 65536.
    let out = eval_main(
        &bundle,
        &consts,
        &Spec {
            gear: &gear,
            nodes: &[20, 21, 7960, 65536],
            tree_xml: r#"<Sockets><Socket nodeId="20" itemId="1"/><Socket nodeId="21" itemId="2"/><Socket nodeId="7960" itemId="3"/></Sockets>"#,
            ..Spec::default()
        },
        &tree_nodes,
    )?;
    // Magic jewel merges 1.5 + 1.5 = 3.0 -> 3.0 * 1.5 = 4.5; Cluster small 2.0 * 1.35 = 2.7 -> 7.2.
    assert!(
        (out.stat("LifeRegen") - 7.2).abs() < 1e-6,
        "LifeRegen got {}",
        out.stat("LifeRegen")
    );
    Ok(())
}

#[test]
fn p1_3_17_cluster_multiline_stats_and_ascendancy_collision() -> TestResult {
    let mut bundle = data()?;
    bundle.bases.push(serde_json::from_value(base_json(
        "Large Cluster Jewel",
        "Jewel",
        &Value::Null,
        &Value::Null,
    ))?);
    bundle.bases.push(serde_json::from_value(base_json(
        "Gold Amulet",
        "Amulet",
        &Value::Null,
        &Value::Null,
    ))?);
    bundle.bases.push(serde_json::from_value(base_json(
        "Crimson Jewel",
        "Jewel",
        &Value::Null,
        &Value::Null,
    ))?);
    let tree_val = json!({
        "game": "poe1", "tree_version": "3_30", "upstream_commit": "test",
        "classes": [{"id": 1, "name": "Marauder", "base_str": 32, "base_dex": 14, "base_int": 14,
                     "start_node": START, "ascendancies": []}],
        "groups": [],
        "nodes": [
            {"id": START, "name": "Marauder", "kind": "class_start", "ascendancy_name": null,
             "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
             "out_edges": [], "in_edges": [], "stats": [], "grant_passive_points": 0},
            {"id": 7960, "name": "Outer Socket", "kind": "jewel_socket", "ascendancy_name": null,
             "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
             "out_edges": [], "in_edges": [], "stats": [], "grant_passive_points": 0},
            {"id": 20, "name": "Flesh Socket", "kind": "jewel_socket", "ascendancy_name": null,
             "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
             "out_edges": [], "in_edges": [], "stats": [], "grant_passive_points": 0},
            {"id": 21, "name": "Flame Socket", "kind": "jewel_socket", "ascendancy_name": null,
             "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
             "out_edges": [], "in_edges": [], "stats": [], "grant_passive_points": 0},
            {"id": 3000, "name": "Sanctuary", "kind": "notable", "ascendancy_name": "Inquisitor",
             "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
             "out_edges": [], "in_edges": [], "stats": ["+50 to Intelligence"], "grant_passive_points": 0},
            {"id": 3001, "name": "Sanctuary", "kind": "notable", "ascendancy_name": null,
             "class_start_index": null, "group_id": 1, "orbit": null, "orbit_index": null,
             "out_edges": [], "in_edges": [], "stats": ["+20 to Strength"], "grant_passive_points": 0},
            {"id": 3002, "name": "Lone Messenger", "kind": "keystone", "ascendancy_name": null,
             "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
             "out_edges": [], "in_edges": [],
             "stats": ["+10 to\nDexterity\n+15 to Armour"], "grant_passive_points": 0}
        ]
    });
    let tree_data: pob_data_gen::tree::PassiveTreeData = serde_json::from_value(tree_val)?;
    let gear = [
        Gear {
            slot: "Jewel 7960",
            text: item("Large Cluster Jewel", &["Adds Lone Messenger"]),
        },
        Gear {
            slot: "Amulet",
            text: item("Gold Amulet", &["Allocates Sanctuary"]),
        },
        Gear {
            slot: "Jewel 20",
            text: item("Crimson Jewel", &[])
                .replace("Implicits: 0", "Requires Class Marauder\nImplicits: 0")
                + "Allocates Sanctuary if you have the matching modifier on Forbidden Flesh",
        },
        Gear {
            slot: "Jewel 21",
            text: item("Crimson Jewel", &[])
                .replace("Implicits: 0", "Requires Class Marauder\nImplicits: 0")
                + "Allocates Sanctuary if you have the matching modifier on Forbidden Flame",
        },
    ];
    let spec = Spec {
        gear: &gear,
        nodes: &[7960, 65568, 20, 21],
        tree_xml: r#"<Sockets><Socket nodeId="7960" itemId="1"/><Socket nodeId="20" itemId="3"/><Socket nodeId="21" itemId="4"/></Sockets>"#,
        ..Spec::default()
    };
    let bundle: GameDataBundle = serde_json::from_value(serde_json::to_value(&bundle)?)?;
    let out = calculate_build_with_constants(
        &build_xml(&spec)?,
        &tree_data,
        &bundle,
        Some(&constants()?),
    )?;
    // Cluster keystone splits + wraps: +10 Dex, +15 Armour; Anoint gets regular Sanctuary;
    // Forbidden Flesh+Flame gets ascendancy Sanctuary (+50 Int).
    assert_eq!(out.stat("Str"), 52.0);
    assert_eq!(out.stat("Dex"), 24.0);
    assert_eq!(out.stat("Int"), 64.0);
    assert_eq!(out.stat("Armour"), 15.0);
    Ok(())
}
