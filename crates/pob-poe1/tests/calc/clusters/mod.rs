//! Cluster jewel subgraphs, adorned scaling, cluster descriptor parsing, and the cluster jewel
//! facts of the game data.

mod game_data;
mod layout;
mod positions;

use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::calculate_build;
use serde_json::{Value, json};

use crate::{
    Gear, Node, START, Spec, TestResult, base_json, build_xml, constants, data, item, run, tree,
};

use crate::calc::fixtures::{START_NODE, eval_main};

/// The test bundle with the cluster and plain jewel bases.
fn cluster_bundle() -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    for base in [
        "Large Cluster Jewel",
        "Medium Cluster Jewel",
        "Crimson Jewel",
    ] {
        bundle.bases.push(serde_json::from_value(base_json(
            base,
            "Jewel",
            &Value::Null,
            &Value::Null,
        ))?);
    }
    Ok(serde_json::from_value(serde_json::to_value(&bundle)?)?)
}

#[test]
fn socketed_jewel_and_cluster_jewel_subgraph_apply_only_allocated_nodes() -> TestResult {
    let bundle = cluster_bundle()?;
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
    let plain = run(&Spec::default(), &[START_NODE])?;
    let out = calculate_build(
        &build_xml(&spec)?,
        &tree(&tree_nodes)?,
        &bundle,
        &constants()?,
        crate::parser(),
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

#[test]
fn cluster_descriptors_do_not_leak_phantom_mods_or_adorned_scale() -> TestResult {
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
    let plain = run(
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
fn cluster_and_adorned_use_scale_add_list_precision() -> TestResult {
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
    consts.high_precision_mods.push(serde_json::from_value(
        json!({"name": "LifeRegen", "mod_type": "BASE", "precision": 1}),
    )?);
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

/// A Marauder tree with the given nodes.
fn marauder_tree(nodes: &Value) -> Result<pob_data_gen::tree::PassiveTreeData, serde_json::Error> {
    serde_json::from_value(json!({
        "mastery_effects": {},
        "game": "poe1", "tree_version": "3_30", "upstream_commit": "test",
        "classes": [{"id": 1, "name": "Marauder", "base_str": 32, "base_dex": 14, "base_int": 14,
                     "start_node": START, "ascendancies": []}],
        "groups": [],
        "nodes": nodes,
    }))
}

#[test]
fn cluster_multiline_stats_and_ascendancy_collision() -> TestResult {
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
    let tree_data = marauder_tree(&json!([
        {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": START, "name": "Marauder", "kind": "class_start", "ascendancy_name": null,
         "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
         "out_edges": [], "in_edges": [], "stats": [], "grant_passive_points": 0},
        {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 7960, "name": "Outer Socket", "kind": "jewel_socket", "ascendancy_name": null,
         "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
         "out_edges": [], "in_edges": [], "stats": [], "grant_passive_points": 0},
        {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 20, "name": "Flesh Socket", "kind": "jewel_socket", "ascendancy_name": null,
         "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
         "out_edges": [], "in_edges": [], "stats": [], "grant_passive_points": 0},
        {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 21, "name": "Flame Socket", "kind": "jewel_socket", "ascendancy_name": null,
         "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
         "out_edges": [], "in_edges": [], "stats": [], "grant_passive_points": 0},
        {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 3000, "name": "Sanctuary", "kind": "notable", "ascendancy_name": "Inquisitor",
         "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
         "out_edges": [], "in_edges": [], "stats": ["+50 to Intelligence"], "grant_passive_points": 0},
        {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 3001, "name": "Sanctuary", "kind": "notable", "ascendancy_name": null,
         "class_start_index": null, "group_id": 1, "orbit": null, "orbit_index": null,
         "out_edges": [], "in_edges": [], "stats": ["+20 to Strength"], "grant_passive_points": 0},
        {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 3002, "name": "Lone Messenger", "kind": "keystone", "ascendancy_name": null,
         "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
         "out_edges": [], "in_edges": [],
         "stats": ["+10 to\nDexterity\n+15 to Armour"], "grant_passive_points": 0}
    ]))?;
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
    let out = calculate_build(
        &build_xml(&spec)?,
        &tree_data,
        &bundle,
        &constants()?,
        crate::parser(),
    )?;
    // Cluster keystone splits + wraps: +10 Dex, +15 Armor; Anoint gets regular Sanctuary;
    // Forbidden Flesh+Flame gets ascendancy Sanctuary (+50 Int).
    assert_eq!(out.stat("Str"), 52.0);
    assert_eq!(out.stat("Dex"), 24.0);
    assert_eq!(out.stat("Int"), 64.0);
    assert_eq!(out.stat("Armour"), 15.0);
    Ok(())
}

#[test]
fn forbidden_pair_allocates_ascendant_choice_node() -> TestResult {
    let mut bundle = data()?;
    bundle.bases.push(serde_json::from_value(base_json(
        "Crimson Jewel",
        "Jewel",
        &Value::Null,
        &Value::Null,
    ))?);
    let node = |id: u32, name: &str, kind: &str, ascendancy: Value, stats: &[&str]| {
        json!({"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": id, "name": name, "kind": kind, "ascendancy_name": ascendancy,
               "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
               "out_edges": [], "in_edges": [], "stats": stats, "grant_passive_points": 0})
    };
    let mut choice = node(
        3000,
        "Pathfinder",
        "normal",
        json!("Ascendant"),
        &["+30 to Dexterity"],
    );
    choice["multiple_choice_option"] = json!(true);
    let tree_data = marauder_tree(&json!([
        node(START, "Marauder", "class_start", Value::Null, &[]),
        node(20, "Flesh Socket", "jewel_socket", Value::Null, &[]),
        node(21, "Flame Socket", "jewel_socket", Value::Null, &[]),
        choice,
        // Normal nodes of other ascendancies cannot be allocated by name.
        node(
            3001,
            "Iron Hide",
            "normal",
            json!("Juggernaut"),
            &["+40 to Strength"]
        ),
    ]))?;
    let jewel = |side: &str| {
        item("Crimson Jewel", &[]).replace("Implicits: 0", "Requires Class Marauder\nImplicits: 0")
            + "Allocates Pathfinder if you have the matching modifier on Forbidden "
            + side
            + "\nAllocates Iron Hide if you have the matching modifier on Forbidden "
            + side
    };
    let gear = [
        Gear {
            slot: "Jewel 20",
            text: jewel("Flesh"),
        },
        Gear {
            slot: "Jewel 21",
            text: jewel("Flame"),
        },
    ];
    let spec = Spec {
        gear: &gear,
        nodes: &[20, 21],
        tree_xml: r#"<Sockets><Socket nodeId="20" itemId="1"/><Socket nodeId="21" itemId="2"/></Sockets>"#,
        ..Spec::default()
    };
    let out = calc_on_tree(&spec, &tree_data, &bundle)?;
    assert_eq!(out.stat("Dex"), 44.0);
    assert_eq!(out.stat("Str"), 32.0);
    Ok(())
}

fn calc_on_tree(
    spec: &Spec<'_>,
    tree_data: &pob_data_gen::tree::PassiveTreeData,
    bundle: &GameDataBundle,
) -> Result<pob_poe1::calc::Poe1CalcOutput, Box<dyn std::error::Error>> {
    Ok(calculate_build(
        &build_xml(spec)?,
        tree_data,
        bundle,
        &constants()?,
        crate::parser(),
    )?)
}

#[test]
fn split_personality_counts_nodes_through_an_allocated_cluster_subgraph() -> TestResult {
    let bundle = cluster_bundle()?;
    let mut tree_data = tree(&[
        START_NODE,
        Node(7960, "Outer Socket", "jewel_socket", &[]),
        Node(29712, "Medium Socket", "jewel_socket", &[]),
    ])?;
    // The large cluster socket is the only tree node that connects to the class start. The
    // path from the inner socket to it runs through the cluster subgraph links.
    let outer = tree_data
        .nodes
        .iter_mut()
        .find(|node| node.id == 7960)
        .ok_or("missing outer socket")?;
    outer.out_edges.push(START);
    let gear = [
        Gear {
            slot: "Jewel 7960",
            text: item(
                "Large Cluster Jewel",
                &[
                    "Adds 8 Passive Skills",
                    "2 Added Passive Skills are Jewel Sockets",
                ],
            ),
        },
        Gear {
            slot: "Jewel 29712",
            text: item(
                "Crimson Jewel",
                &[
                    "+10 to Strength",
                    "This Jewel's Socket has 10% increased Effect per Allocated Passive Skill between it and your Class' Starting Location",
                ],
            ),
        },
    ];
    let strength = |nodes: &'static [u32]| -> Result<f64, Box<dyn std::error::Error>> {
        let spec = Spec {
            nodes,
            gear: &gear,
            tree_xml: r#"<Sockets><Socket nodeId="7960" itemId="1"/><Socket nodeId="29712" itemId="2"/></Sockets>"#,
            ..Spec::default()
        };
        Ok(calc_on_tree(&spec, &tree_data, &bundle)?.stat("Str"))
    };
    let plain = run(&Spec::default(), &[START_NODE])?.stat("Str");
    // The chain from the inner socket back to the class start is not allocated: no scaling.
    let cut = strength(&[29712])?;
    assert_eq!(cut, plain + 10.0);
    // Ring of the large cluster: 29712 - 65570 - 65568 (entrance) - socket 7960 - class start.
    // Three allocated nodes lie between the jewel and the class start: +30% effect.
    let linked = strength(&[7960, 65568, 65570, 29712])?;
    assert_eq!(linked, plain + 13.0);
    Ok(())
}
