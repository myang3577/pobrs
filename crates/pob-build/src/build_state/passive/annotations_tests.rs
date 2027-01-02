//! Passive tree annotations of both games through the game-neutral facade.

use pob_core::Game;
use pob_core::tree_annotations::{AnointedNode, UnconnectedNodes};
use serde_json::{Value, json};

use crate::tests::data_with_tree;
use crate::{BuildError, GameData, import_build_input, passive_tree_annotations};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Test nodes: `(id, name, kind, x, y)`. Each node has its own group. Socket 10 is at the origin.
const NODES: [(u32, &str, &str, f64, f64); 5] = [
    (1, "Start", "class_start", -9000.0, 0.0),
    (10, "Jewel Socket", "jewel_socket", 0.0, 0.0),
    (11, "Near", "normal", 500.0, 0.0),
    (15, "Heavy Buffer", "notable", 0.0, -500.0),
    (14, "Far", "normal", 0.0, 9000.0),
];

/// Data for `game` with the test nodes and a class with ID 1.
fn annotation_data(game: Game, class: &str) -> Result<GameData, Box<dyn std::error::Error>> {
    let version = match game {
        Game::Poe1 => "3_30",
        Game::Poe2 => "0_5",
    };
    let nodes: Vec<Value> = NODES
        .iter()
        .map(|&(id, name, kind, _, _)| {
            json!({"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": id, "name": name, "kind": kind, "ascendancy_name": null,
                   "class_start_index": null, "group_id": id, "orbit": 0, "orbit_index": 0,
                   "out_edges": [], "in_edges": [], "stats": [], "grant_passive_points": 0})
        })
        .collect();
    let groups: Vec<Value> = NODES
        .iter()
        .map(|&(id, _, _, x, y)| json!({"id": id, "x": x, "y": y, "orbits": [0], "nodes": [id]}))
        .collect();
    data_with_tree(
        game,
        json!({
            "mastery_effects": {},
            "game": game, "tree_version": version, "upstream_commit": "test",
            "classes": [{"id": 1, "name": class, "base_str": 20, "base_dex": 10, "base_int": 10,
                         "start_node": 1, "ascendancies": []}],
            "groups": groups, "nodes": nodes,
        }),
    )
}

/// A build with an amulet and a jewel in socket 10.
fn build_xml(game: Game, class: &str, amulet: &str, jewel: &str) -> String {
    let (root, jewel_base) = match game {
        Game::Poe1 => ("PathOfBuilding", "Cobalt Jewel"),
        Game::Poe2 => ("PathOfBuilding2", "Time-Lost Ruby"),
    };
    format!(
        "<{root}><Build level=\"90\" className=\"{class}\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1,10,11\"><Sockets>\
         <Socket nodeId=\"10\" itemId=\"2\"/></Sockets></Spec></Tree>\
         <Items activeItemSet=\"1\">\
         <Item id=\"1\">Rarity: RARE\nTest Amulet\nGold Amulet\n{amulet}</Item>\
         <Item id=\"2\">Rarity: RARE\nTest Jewel\n{jewel_base}\n{jewel}</Item>\
         <ItemSet id=\"1\"><Slot name=\"Amulet\" itemId=\"1\"/></ItemSet></Items>\
         <Config activeConfigSet=\"1\"><ConfigSet id=\"1\"/></Config></{root}>"
    )
}

fn heavy_buffer(source: &str) -> AnointedNode {
    AnointedNode {
        node_id: 15,
        name: "Heavy Buffer".to_owned(),
        source: source.to_owned(),
    }
}

#[test]
fn poe1_anointed_notable_and_radius_jewel_are_annotated() -> TestResult {
    let game_data = annotation_data(Game::Poe1, "Marauder")?;
    let doc = import_build_input(&build_xml(
        Game::Poe1,
        "Marauder",
        "Allocates Heavy Buffer",
        "Radius: Small\nPassives in Radius can be Allocated without being connected to your tree",
    ))?;
    let annotations = passive_tree_annotations(&doc, &game_data)?;
    // `PoE` 1 names a rare item by its title and base, like upstream `Item.lua`.
    assert_eq!(
        annotations.anointed_nodes,
        [heavy_buffer("Test Amulet, Gold Amulet")]
    );
    let [jewel] = annotations.jewel_radii.as_slice() else {
        return Err(format!("expected one jewel radius: {:?}", annotations.jewel_radii).into());
    };
    assert_eq!(jewel.socket_id, 10);
    assert_eq!(jewel.item_name, "Test Jewel, Cobalt Jewel");
    assert_eq!((jewel.inner_radius, jewel.outer_radius), (0.0, 960.0));
    assert_eq!(jewel.affected_nodes, [11, 15]);
    assert_eq!(annotations.unconnected_nodes, [near_nodes()]);
    Ok(())
}

/// The nodes in the radius of socket 10 that its jewel lets the spec allocate without a path.
fn near_nodes() -> UnconnectedNodes {
    UnconnectedNodes {
        holders: vec![10],
        node_ids: vec![11, 15],
    }
}

#[test]
fn poe2_jewel_lets_the_spec_allocate_nodes_in_radius_without_a_path() -> TestResult {
    let game_data = annotation_data(Game::Poe2, "Sorceress")?;
    let doc = import_build_input(&build_xml(
        Game::Poe2,
        "Sorceress",
        "",
        "Radius: Small\nPassives in Radius can be Allocated without being connected to your tree",
    ))?;
    let annotations = passive_tree_annotations(&doc, &game_data)?;
    assert_eq!(annotations.unconnected_nodes, [near_nodes()]);
    Ok(())
}

#[test]
fn poe2_instilled_notable_is_annotated() -> TestResult {
    let game_data = annotation_data(Game::Poe2, "Sorceress")?;
    let doc = import_build_input(&build_xml(
        Game::Poe2,
        "Sorceress",
        "Allocates Heavy Buffer",
        "+5 to Strength",
    ))?;
    let annotations = passive_tree_annotations(&doc, &game_data)?;
    assert_eq!(annotations.anointed_nodes, [heavy_buffer("Test Amulet")]);
    assert_eq!(annotations.jewel_radii, []);
    Ok(())
}

#[test]
fn game_data_for_other_game_is_an_error() -> TestResult {
    let game_data = annotation_data(Game::Poe2, "Marauder")?;
    let doc = import_build_input(&build_xml(
        Game::Poe1,
        "Marauder",
        "Allocates Heavy Buffer",
        "",
    ))?;
    assert!(matches!(
        passive_tree_annotations(&doc, &game_data),
        Err(BuildError::GameMismatch { .. })
    ));
    Ok(())
}

/// Upstream `data.setJewelRadiiGlobally`: a tree up to 3.15 has the radii from before 3.16, and
/// no Very Large radius.
#[test]
fn a_tree_up_to_3_15_has_the_old_jewel_radii() -> TestResult {
    let mut game_data = annotation_data(Game::Poe1, "Marauder")?;
    "3_15".clone_into(&mut game_data.tree.tree_version);
    let radius = |label: &str| -> Result<Vec<(f64, f64)>, Box<dyn std::error::Error>> {
        let jewel = format!("Radius: {label}\n+10 to Strength");
        let doc = import_build_input(&build_xml(Game::Poe1, "Marauder", "", &jewel))?;
        let annotations = passive_tree_annotations(&doc, &game_data)?;
        Ok(annotations
            .jewel_radii
            .iter()
            .map(|jewel| (jewel.inner_radius, jewel.outer_radius))
            .collect())
    };
    assert_eq!(radius("Large")?, [(0.0, 1500.0)]);
    assert_eq!(radius("Very Large")?, []);
    let radii = crate::jewel_radii(&game_data, &game_data.tree);
    assert_eq!(radii.len(), 8);
    assert_eq!(radii.get(2).map(|radius| radius.outer), Some(1500.0));
    Ok(())
}
