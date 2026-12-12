//! Tests for the passive tree annotations of the build view.

use pob_core::Game;
use serde_json::json;

use crate::tests::{test_bundle_internal, test_state};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The amulet allocates the notable `Brute`. The jewel in socket 5 has a small radius.
const ANNOTATED_XML: &str = "<PathOfBuilding><Build level=\"30\" className=\"Marauder\"/>\
    <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1,5\"><Sockets>\
    <Socket nodeId=\"5\" itemId=\"2\"/></Sockets></Spec></Tree>\
    <Items activeItemSet=\"1\">\
    <Item id=\"1\">Rarity: RARE\nGlyph Charm\nOnyx Amulet\nAllocates Brute</Item>\
    <Item id=\"2\">Rarity: RARE\nRing Eye\nCrimson Jewel\nRadius: Small\n+5 to Strength</Item>\
    <ItemSet id=\"1\"><Slot name=\"Amulet\" itemId=\"1\"/></ItemSet></Items></PathOfBuilding>";

/// The test bundle with each node in its own group: the socket at the origin, `Brute` inside the
/// small radius, and the start far outside it.
pub(crate) fn positioned_bundle() -> Result<pob_app::GameBundle, Box<dyn std::error::Error>> {
    let mut bundle = test_bundle_internal(Game::Poe1)?;
    let mut tree = serde_json::to_value(&bundle.tree)?;
    tree["groups"] = json!([
        {"id": 1, "x": -5000.0, "y": 0.0, "orbits": [0], "nodes": [1]},
        {"id": 2, "x": 400.0, "y": 0.0, "orbits": [0], "nodes": [2]},
        {"id": 3, "x": 5000.0, "y": 0.0, "orbits": [0], "nodes": [3]},
        {"id": 5, "x": 0.0, "y": 0.0, "orbits": [0], "nodes": [5]},
    ]);
    for node in tree["nodes"].as_array_mut().ok_or("tree has no nodes")? {
        node["group_id"] = node["id"].clone();
        node["orbit"] = json!(0);
        node["orbit_index"] = json!(0);
    }
    bundle.tree = serde_json::from_value(tree)?;
    bundle
        .trees
        .insert(bundle.tree.tree_version.clone(), bundle.tree.clone());
    Ok(bundle)
}

#[test]
fn view_lists_anointed_nodes_and_jewel_radii_once_game_data_loads() -> TestResult {
    let state = test_state();
    state.import_build(ANNOTATED_XML)?;
    let unloaded = state.build_view()?.ok_or("missing view")?;
    assert_eq!(
        unloaded.tree_annotations,
        pob_app::PassiveTreeAnnotations::default()
    );
    let json = serde_json::to_value(&unloaded)?;
    assert_eq!(
        json["tree_annotations"],
        json!({"anointed_nodes": [], "timeless_nodes": [], "jewel_radii": [], "class_start_paths": [], "threshold_sockets": []})
    );

    state.lock()?.load_bundle(positioned_bundle()?);
    let view = state.build_view()?.ok_or("missing view")?;
    let annotations = &view.tree_annotations;
    let [anointed] = annotations.anointed_nodes.as_slice() else {
        return Err(format!("expected one anointed node: {annotations:?}").into());
    };
    assert_eq!((anointed.node_id, anointed.name.as_str()), (2, "Brute"));
    assert!(anointed.source.starts_with("Glyph Charm"), "{anointed:?}");
    let [jewel] = annotations.jewel_radii.as_slice() else {
        return Err(format!("expected one jewel radius: {annotations:?}").into());
    };
    assert_eq!(jewel.socket_id, 5);
    assert_eq!((jewel.inner_radius, jewel.outer_radius), (0.0, 960.0));
    assert_eq!(jewel.affected_nodes, [2]);
    Ok(())
}
