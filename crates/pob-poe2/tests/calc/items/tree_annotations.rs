//! Passive tree annotations: instilled notables and jewel radii.

use pob_core::build_xml::BuildDocument;
use pob_core::tree_annotations::{AnointedNode, PassiveTreeAnnotations, RadiusAttributes};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use pob_poe2::calc::passive_tree_annotations;
use serde_json::json;

use crate::common::builders::sorceress_class;

/// Test nodes: `(id, name, kind, x)`. The jewel socket is node 2 at the origin.
const NODES: [(u32, &str, &str, f64); 7] = [
    (1, "Start", "class_start", -9000.0),
    (2, "Jewel Socket", "jewel_socket", 0.0),
    (3, "Heavy Buffer", "notable", 500.0),
    (4, "Far", "normal", 5000.0),
    (5, "Ring", "normal", 700.0),
    (6, "Edge", "normal", 900.0),
    (7, "Swap Socket", "jewel_socket", -5000.0),
];

/// A jewel socket without a group, so without a position.
const UNPLACED_SOCKET: u32 = 8;

fn tree() -> Result<PassiveTreeData, String> {
    let groups: Vec<_> = NODES
        .iter()
        .map(|&(id, _, _, x)| json!({"id": id, "x": x, "y": 0.0, "orbits": [0], "nodes": [id]}))
        .collect();
    let mut nodes: Vec<_> = NODES
        .iter()
        .map(|&(id, name, kind, _)| {
            json!({"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": id, "name": name, "kind": kind, "stats": [], "in_edges": [],
                   "out_edges": [], "grant_passive_points": 0, "group_id": id, "orbit": 0,
                   "orbit_index": 0})
        })
        .collect();
    nodes.push(
        json!({"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": UNPLACED_SOCKET, "name": "Unplaced Socket", "kind": "jewel_socket",
                      "stats": [], "in_edges": [], "out_edges": [], "grant_passive_points": 0}),
    );
    serde_json::from_value(json!({
        "mastery_effects": {},
        "game": "poe2", "tree_version": "0_5", "upstream_commit": "t", "groups": groups,
        "nodes": nodes, "classes": [sorceress_class()]
    }))
    .map_err(|e| e.to_string())
}

/// Item XML with a rare item of a base and lines.
fn item(id: u32, name: &str, base: &str, lines: &str) -> String {
    format!("<Item id=\"{id}\">Rarity: RARE\n{name}\n{base}\n{lines}</Item>")
}

/// Annotations of a build with the inner XML of a spec and of the items.
fn annotate(spec: &str, items: &str) -> Result<PassiveTreeAnnotations, String> {
    annotate_in(&tree()?, spec, items)
}

/// Annotations of a build on `tree` with the inner XML of a spec and of the items.
fn annotate_in(
    tree: &PassiveTreeData,
    spec: &str,
    items: &str,
) -> Result<PassiveTreeAnnotations, String> {
    let xml = format!(
        "<PathOfBuilding2><Build level=\"1\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"7\" {spec}</Spec></Tree>\
         <Items activeItemSet=\"1\">{items}</Items>\
         <Skills/><Config activeConfigSet=\"1\"><ConfigSet id=\"1\"/></Config></PathOfBuilding2>"
    );
    let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
    let data: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(
        json!({"game": "poe2", "upstream_commit": "t", "gems": [], "bases": [], "skills": []}),
    ))
    .map_err(|e| e.to_string())?;
    Ok(passive_tree_annotations(&doc, tree, &data))
}

/// Annotations of a build with an amulet and a jewel in socket 2.
fn annotations(amulet: &str, jewel: &str) -> Result<PassiveTreeAnnotations, String> {
    let items = format!(
        "{}{}<ItemSet id=\"1\"><Slot name=\"Amulet\" itemId=\"1\"/></ItemSet>",
        item(1, "Test Amulet", "Gold Amulet", amulet),
        item(2, "Test Jewel", "Time-Lost Ruby", jewel),
    );
    annotate(
        "nodes=\"1,2\"><Sockets><Socket itemId=\"2\" nodeId=\"2\"/></Sockets>",
        &items,
    )
}

fn heavy_buffer(source: &str) -> AnointedNode {
    AnointedNode {
        node_id: 3,
        name: "Heavy Buffer".to_owned(),
        source: source.to_owned(),
    }
}

#[test]
fn instilled_amulet_names_the_node_and_the_item() -> Result<(), String> {
    let found = annotations("Allocates Heavy Buffer", "+5 to Strength")?;
    assert_eq!(found.anointed_nodes, [heavy_buffer("Test Amulet")]);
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
    // Small reaches 1000, scaled by 0.84 to 840.
    let small = annotations("", "Radius: Small\n+5 to Strength")?;
    let [jewel] = small.jewel_radii.as_slice() else {
        return Err(format!(
            "expected one jewel radius: {:?}",
            small.jewel_radii
        ));
    };
    assert_eq!(jewel.socket_id, 2);
    assert_eq!(jewel.item_name, "Test Jewel");
    assert_eq!((jewel.inner_radius, jewel.outer_radius), (0.0, 840.0));
    assert_eq!(jewel.affected_nodes, [3, 5]);
    // Medium reaches 1150, scaled to 966.
    let upgraded = annotations("", "Radius: Small\nUpgrades Radius to Medium")?;
    let [jewel] = upgraded.jewel_radii.as_slice() else {
        return Err(format!(
            "expected one jewel radius: {:?}",
            upgraded.jewel_radii
        ));
    };
    assert!((jewel.outer_radius - 966.0).abs() < 1e-9);
    assert_eq!(jewel.affected_nodes, [3, 5, 6]);
    // Very Small ring: 650 to 950, scaled to 546 to 798.
    let ring = annotations(
        "",
        "Radius: Variable\nOnly affects Passives in Very Small Ring",
    )?;
    let [jewel] = ring.jewel_radii.as_slice() else {
        return Err(format!("expected one jewel radius: {:?}", ring.jewel_radii));
    };
    assert!((jewel.inner_radius - 546.0).abs() < 1e-9);
    assert!((jewel.outer_radius - 798.0).abs() < 1e-9);
    assert_eq!(jewel.affected_nodes, [5]);
    Ok(())
}

#[test]
fn allocates_jewel_in_a_tree_socket_names_the_jewel() -> Result<(), String> {
    let found = annotations("", "Allocates Heavy Buffer")?;
    assert_eq!(found.anointed_nodes, [heavy_buffer("Test Jewel")]);
    Ok(())
}

#[test]
fn node_that_two_items_allocate_is_listed_once() -> Result<(), String> {
    let found = annotations(
        "Allocates Heavy Buffer\nAllocates Heavy Buffer",
        "Allocates Heavy Buffer",
    )?;
    assert_eq!(found.anointed_nodes, [heavy_buffer("Test Amulet")]);
    Ok(())
}

/// Anointed nodes of a build with a staff that has one jewel socket in each weapon set, and
/// `Allocates Heavy Buffer` items in `slots`. The tree socket 7 belongs to weapon set 2.
fn weapon_set_anoints(slots: &[&str], second_set: bool) -> Result<Vec<AnointedNode>, String> {
    let assigned = slots.iter().fold(String::new(), |acc, name| {
        acc + &format!("<Slot name=\"{name}\" itemId=\"3\"/>")
    });
    let items = format!(
        "{}{}{}<ItemSet id=\"1\" useSecondWeaponSet=\"{second_set}\">\
         <Slot name=\"Weapon 1\" itemId=\"1\"/><Slot name=\"Weapon 1 Swap\" itemId=\"1\"/>\
         {assigned}</ItemSet>",
        item(1, "Test Staff", "Longstaff", "Sockets: J"),
        item(2, "Swap Jewel", "Time-Lost Ruby", "Allocates Heavy Buffer"),
        item(3, "Socketed", "Time-Lost Ruby", "Allocates Heavy Buffer"),
    );
    let spec = "nodes=\"1,7\"><Sockets><Socket itemId=\"2\" nodeId=\"7\"/></Sockets>\
                <WeaponSet2 nodes=\"7\"/>";
    Ok(annotate(spec, &items)?.anointed_nodes)
}

#[test]
fn allocates_jewel_in_an_item_socket_counts_up_to_the_socket_count() -> Result<(), String> {
    let found = weapon_set_anoints(&["Weapon 1 Jewel Socket 1"], false)?;
    assert_eq!(found, [heavy_buffer("Socketed")]);
    let beyond = weapon_set_anoints(&["Weapon 1 Jewel Socket 2"], false)?;
    assert_eq!(beyond, []);
    Ok(())
}

#[test]
fn inactive_weapon_set_items_and_sockets_are_left_out() -> Result<(), String> {
    for slot in ["Weapon 1 Swap Jewel Socket 1", "Weapon 2 Swap"] {
        assert_eq!(weapon_set_anoints(&[slot], false)?, [], "{slot}");
    }
    // With the second set, the swap slots and the tree socket of weapon set 2 apply.
    let swapped = weapon_set_anoints(&["Weapon 1 Swap Jewel Socket 1"], true)?;
    assert_eq!(swapped, [heavy_buffer("Socketed")]);
    let tree_socket = weapon_set_anoints(&["Weapon 1 Jewel Socket 1"], true)?;
    assert_eq!(tree_socket, [heavy_buffer("Swap Jewel")]);
    Ok(())
}

#[test]
fn socket_without_a_position_has_no_radius() -> Result<(), String> {
    let items = format!(
        "{}<ItemSet id=\"1\"/>",
        item(
            2,
            "Test Jewel",
            "Time-Lost Ruby",
            "Radius: Small\n+5 to Strength"
        ),
    );
    let spec = format!(
        "nodes=\"1,{UNPLACED_SOCKET}\"><Sockets>\
         <Socket itemId=\"2\" nodeId=\"{UNPLACED_SOCKET}\"/></Sockets>"
    );
    assert_eq!(annotate(&spec, &items)?.jewel_radii, []);
    Ok(())
}

#[test]
fn a_radius_jewel_without_a_radius_line_counts_the_attributes_in_its_radius() -> Result<(), String>
{
    // Socket 2 at the origin; node 3 (allocated) and node 4 (not allocated) are in its radius.
    let node = |id: u32, kind: &str, stats: &[&str]| {
        json!({"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": id,
               "name": format!("Node {id}"), "kind": kind, "stats": stats, "in_edges": [],
               "out_edges": [], "grant_passive_points": 0, "group_id": id, "orbit": 0,
               "orbit_index": 0})
    };
    let group = |id: u32, x: f64| json!({"id": id, "x": x, "y": 0.0, "orbits": [0], "nodes": [id]});
    let tree: PassiveTreeData = serde_json::from_value(json!({
        "mastery_effects": {}, "game": "poe2", "tree_version": "0_5", "upstream_commit": "t",
        "groups": [group(1, -9000.0), group(2, 0.0), group(3, 500.0), group(4, -500.0)],
        "nodes": [node(1, "class_start", &[]), node(2, "jewel_socket", &[]),
                  node(3, "normal", &["+10 to Strength"]), node(4, "normal", &["+10 to Intelligence"])],
        "classes": [sorceress_class()]
    }))
    .map_err(|e| e.to_string())?;
    let spec = "nodes=\"1,2,3\"><Sockets><Socket itemId=\"1\" nodeId=\"2\"/></Sockets>";
    let jewel = item(
        1,
        "Test Jewel",
        "Ruby",
        "Radius: Small\n+10 to maximum Life",
    );
    let attributes = annotate_in(&tree, spec, &jewel)?.radius_attributes;
    let expected = RadiusAttributes {
        socket_id: 2,
        values: [Some(10.0), Some(0.0), Some(0.0)],
    };
    assert_eq!(attributes, [expected]);
    Ok(())
}
