//! Passive tree annotations: instilled notables and jewel radii.

use pob_core::build_xml::BuildDocument;
use pob_core::tree_annotations::{AnointedNode, PassiveTreeAnnotations};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use pob_poe2::calc::passive_tree_annotations;
use serde_json::json;

use crate::common::builders::sorceress_class;

/// Test nodes: `(id, name, kind, x)`. The jewel socket is node 2 at the origin.
const NODES: [(u32, &str, &str, f64); 5] = [
    (1, "Start", "class_start", -9000.0),
    (2, "Jewel Socket", "jewel_socket", 0.0),
    (3, "Heavy Buffer", "notable", 500.0),
    (4, "Far", "normal", 5000.0),
    (5, "Ring", "normal", 900.0),
];

fn tree() -> Result<PassiveTreeData, String> {
    let groups: Vec<_> = NODES
        .iter()
        .map(|&(id, _, _, x)| json!({"id": id, "x": x, "y": 0.0, "orbits": [0], "nodes": [id]}))
        .collect();
    let nodes: Vec<_> = NODES
        .iter()
        .map(|&(id, name, kind, _)| {
            json!({"id": id, "name": name, "kind": kind, "stats": [], "in_edges": [],
                   "out_edges": [], "grant_passive_points": 0, "group_id": id, "orbit": 0,
                   "orbit_index": 0})
        })
        .collect();
    serde_json::from_value(json!({
        "game": "poe2", "tree_version": "0_5", "upstream_commit": "t", "groups": groups,
        "nodes": nodes, "classes": [sorceress_class()]
    }))
    .map_err(|e| e.to_string())
}

/// Annotations of a build with an amulet and a jewel in socket 2.
fn annotations(amulet: &str, jewel: &str) -> Result<PassiveTreeAnnotations, String> {
    let xml = format!(
        "<PathOfBuilding2><Build level=\"1\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"7\" nodes=\"1,2\"><Sockets>\
         <Socket itemId=\"2\" nodeId=\"2\"/></Sockets></Spec></Tree>\
         <Items activeItemSet=\"1\">\
         <Item id=\"1\">Rarity: RARE\nTest Amulet\nGold Amulet\n{amulet}</Item>\
         <Item id=\"2\">Rarity: RARE\nTest Jewel\nTime-Lost Ruby\n{jewel}</Item>\
         <ItemSet id=\"1\"><Slot name=\"Amulet\" itemId=\"1\"/></ItemSet></Items>\
         <Skills/><Config activeConfigSet=\"1\"><ConfigSet id=\"1\"/></Config></PathOfBuilding2>"
    );
    let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
    let data: GameDataBundle = serde_json::from_value(
        json!({"game": "poe2", "upstream_commit": "t", "gems": [], "bases": [], "skills": []}),
    )
    .map_err(|e| e.to_string())?;
    Ok(passive_tree_annotations(&doc, &tree()?, &data))
}

#[test]
fn instilled_amulet_names_the_node_and_the_item() -> Result<(), String> {
    let found = annotations("Allocates Heavy Buffer", "+5 to Strength")?;
    let expected = AnointedNode {
        node_id: 3,
        name: "Heavy Buffer".to_owned(),
        source: "Test Amulet".to_owned(),
    };
    assert_eq!(found.anointed_nodes, [expected]);
    // A jewel without a radius has no highlight.
    assert_eq!(found.jewel_radii, []);
    assert_eq!(found.timeless_nodes, []);
    Ok(())
}

#[test]
fn unknown_instilled_notable_is_left_out() -> Result<(), String> {
    let found = annotations("Allocates Missing Notable", "+5 to Strength")?;
    assert_eq!(found.anointed_nodes, []);
    Ok(())
}

#[test]
fn radius_jewels_list_their_ring_and_nodes() -> Result<(), String> {
    // Small reaches 1000, scaled by 1.2 to 1200.
    let small = annotations("", "Radius: Small\n+5 to Strength")?;
    let [jewel] = small.jewel_radii.as_slice() else {
        return Err(format!(
            "expected one jewel radius: {:?}",
            small.jewel_radii
        ));
    };
    assert_eq!(jewel.socket_id, 2);
    assert_eq!(jewel.item_name, "Test Jewel");
    assert_eq!((jewel.inner_radius, jewel.outer_radius), (0.0, 1200.0));
    assert_eq!(jewel.affected_nodes, [3, 5]);
    // Very Small ring: 650 to 950, scaled to 780 to 1140.
    let ring = annotations(
        "",
        "Radius: Variable\nOnly affects Passives in Very Small Ring",
    )?;
    let [jewel] = ring.jewel_radii.as_slice() else {
        return Err(format!("expected one jewel radius: {:?}", ring.jewel_radii));
    };
    assert!((jewel.inner_radius - 780.0).abs() < 1e-9);
    assert!((jewel.outer_radius - 1140.0).abs() < 1e-9);
    assert_eq!(jewel.affected_nodes, [5]);
    Ok(())
}
