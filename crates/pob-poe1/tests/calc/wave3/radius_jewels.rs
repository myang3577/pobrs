//! Radius jewel effects on passive nodes (`CalcSetup.lua` `buildModListForNode`).

use pob_data_gen::tree::PassiveTreeData;
use pob_poe1::calc::calculate_build_with_constants;
use serde_json::{Value, json};

use crate::{Gear, Spec, TestResult, build_xml, data};

/// Node id, kind, position (each node has its own group), and stat lines.
type NodeDef = (u32, &'static str, (f64, f64), &'static [&'static str]);

/// Socket 10 sits at the origin of the radius. 960 is the small and 1800 the large radius.
const NODES: [NodeDef; 6] = [
    (1, "class_start", (-9000.0, 0.0), &[]),
    (10, "jewel_socket", (0.0, 0.0), &[]),
    (11, "normal", (500.0, 0.0), &["+10 to Strength"]),
    (12, "normal", (1500.0, 0.0), &["+20 to Strength"]),
    (13, "normal", (0.0, 800.0), &["+10 to Dexterity"]),
    (14, "normal", (0.0, 3000.0), &["+40 to Strength"]),
];

fn tree() -> Result<PassiveTreeData, serde_json::Error> {
    let node = |&(id, kind, _, stats): &NodeDef| -> Value {
        json!({
            "id": id, "name": format!("Node {id}"), "kind": kind, "ascendancy_name": null,
            "class_start_index": null, "group_id": id, "orbit": 0, "orbit_index": 0,
            "out_edges": [], "in_edges": [], "stats": stats, "grant_passive_points": 0
        })
    };
    let group = |&(id, _, (x, y), _): &NodeDef| json!({"id": id, "x": x, "y": y, "orbits": [0], "nodes": [id]});
    serde_json::from_value(json!({
        "game": "poe1", "tree_version": "3_30", "upstream_commit": "test",
        "classes": [{"id": 1, "name": "Marauder", "base_str": 32, "base_dex": 14, "base_int": 14,
                     "start_node": 1, "ascendancies": []}],
        "groups": NODES.iter().map(group).collect::<Vec<_>>(),
        "nodes": NODES.iter().map(node).collect::<Vec<_>>(),
    }))
}

/// Returns `(Str, Dex)` with an optional jewel line and radius in the socket.
fn attributes(radius: &str, line: Option<&str>) -> Result<(f64, f64), Box<dyn std::error::Error>> {
    let gear = line.map(|line| Gear {
        slot: "Jewel 10",
        text: format!(
            "Rarity: RARE\nTest Jewel\nCobalt Jewel\nRadius: {radius}\nImplicits: 0\n{line}"
        ),
    });
    let spec = Spec {
        nodes: &[1, 10, 11, 12, 13, 14],
        gear: gear.as_slice(),
        tree_xml: "<Sockets><Socket nodeId=\"10\" itemId=\"1\"/></Sockets>",
        ..Spec::default()
    };
    let out = calculate_build_with_constants(&build_xml(&spec)?, &tree()?, &data()?, None)?;
    Ok((out.stat("Str"), out.stat("Dex")))
}

#[test]
fn also_grant_applies_to_allocated_nodes_in_the_radius_only() -> TestResult {
    let (str_base, dex_base) = attributes("Large", None)?;
    let line = "Passive Skills in Radius also grant +2 to all Attributes";
    // Nodes 11, 12, and 13 are inside 1800. Node 14 is outside.
    let (strength, dexterity) = attributes("Large", Some(line))?;
    assert_eq!((strength - str_base, dexterity - dex_base), (6.0, 6.0));
    // Only nodes 11 and 13 are inside 960.
    let (strength, dexterity) = attributes("Small", Some(line))?;
    assert_eq!((strength - str_base, dexterity - dex_base), (4.0, 4.0));
    Ok(())
}

#[test]
fn attribute_transform_moves_node_attributes() -> TestResult {
    let (str_base, dex_base) = attributes("Small", None)?;
    let line = "Dexterity from Passives in Radius is Transformed to Strength";
    let (strength, dexterity) = attributes("Small", Some(line))?;
    assert_eq!(strength - str_base, 10.0);
    assert_eq!(dexterity - dex_base, -10.0);
    Ok(())
}

#[test]
fn per_stat_jewel_counts_allocated_nodes_in_the_radius() -> TestResult {
    let (str_base, _) = attributes("Large", None)?;
    let line = "-1 Strength per 1 Strength on Allocated Passives in Radius";
    let (strength, _) = attributes("Large", Some(line))?;
    // Nodes 11 and 12 add 30 Strength. Node 14 is outside.
    assert_eq!(strength - str_base, -30.0);
    Ok(())
}
