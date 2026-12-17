//! Unit tests for passive tree viewport graph projection and visual metadata.

use serde_json::json;

use super::*;

fn node(id: u32, group: Option<u32>, orbit: u32, ascendancy: Option<&str>) -> serde_json::Value {
    json!({
        "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
        "id": id, "name": format!("N{id}"), "kind": "normal",
        "ascendancy_name": ascendancy, "class_start_index": null,
        "group_id": group, "orbit": group.map(|_| orbit), "orbit_index": 0,
        "out_edges": [], "in_edges": [], "stats": [], "grant_passive_points": 0
    })
}

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The graph view of `tree` with the node views of the test bundle of its game.
fn graph_of(tree: &PassiveTreeData) -> Result<TreeGraphView, Box<dyn std::error::Error>> {
    let bundle = crate::tests::test_bundle_internal(tree.game)?;
    Ok(tree_graph_view(tree, &bundle))
}

fn tree_with(
    nodes: &[serde_json::Value],
    edges: &[[u32; 2]],
) -> Result<PassiveTreeData, serde_json::Error> {
    let mut nodes = nodes.to_vec();
    for [from, to] in edges {
        for entry in &mut nodes {
            if entry["id"] == *from {
                entry["out_edges"] = json!([to]);
            }
            if entry["id"] == *to {
                entry["in_edges"] = json!([from]);
            }
        }
    }
    serde_json::from_value(json!({
        "mastery_effects": {},
        "game": "poe1", "tree_version": "test", "upstream_commit": "test",
        "classes": [],
        "groups": [
            {"id": 7, "x": 100.0, "y": 200.0, "orbits": [0, 2], "nodes": []},
            {"id": 8, "x": 900.0, "y": 900.0, "orbits": [0, 2], "nodes": []}
        ],
        "nodes": nodes
    }))
}

#[test]
fn flags_only_poe1_outer_expansion_sockets() -> TestResult {
    let mut tree = tree_with(
        &[node(1, Some(7), 0, None), node(2491, Some(7), 1, None)],
        &[[1, 2491]],
    )?;
    let poe1_json = serde_json::to_value(graph_of(&tree)?)?;
    let poe1_nodes = poe1_json["nodes"].as_array().ok_or("missing nodes")?;
    let flag = |nodes: &[serde_json::Value], id: u32| {
        nodes
            .iter()
            .find(|n| n["id"] == id)
            .map(|n| n.get("is_expansion_socket").cloned())
    };
    assert_eq!(flag(poe1_nodes, 2491), Some(Some(json!(true))));
    assert_eq!(flag(poe1_nodes, 1), Some(None));

    tree.game = Game::Poe2;
    let poe2_json = serde_json::to_value(graph_of(&tree)?)?;
    let poe2_nodes = poe2_json["nodes"].as_array().ok_or("missing nodes")?;
    assert_eq!(flag(poe2_nodes, 2491), Some(None));
    Ok(())
}

#[test]
fn omits_empty_visual_metadata_in_json() -> TestResult {
    let minimal = tree_with(&[node(1, Some(7), 0, None)], &[])?;
    let minimal_graph = graph_of(&minimal)?;
    let minimal_json = serde_json::to_value(&minimal_graph)?;
    assert!(minimal_json.get("group_backgrounds").is_none());
    assert!(minimal_json.get("class_backgrounds").is_none());
    let first_node = &minimal_json["nodes"][0];
    assert!(first_node.get("icon").is_none());
    assert!(first_node.get("inactive_icon").is_none());
    assert!(first_node.get("active_icon").is_none());
    assert!(first_node.get("active_effect_image").is_none());
    assert!(first_node.get("ascendancy_name").is_none());
    assert!(first_node.get("reminder_text").is_none());
    assert!(first_node.get("flavour_text").is_none());
    assert!(first_node.get("unlock_ascendancy").is_none());
    assert!(first_node.get("unlock_nodes").is_none());
    Ok(())
}

#[test]
fn forwards_tooltip_text_and_unlock_constraint() -> TestResult {
    let mut rich = node(1, Some(7), 0, None);
    rich["reminder_text"] = json!(["(Recently refers to the past 4 seconds)"]);
    rich["flavour_text"] = json!(["Line one", "Line two"]);
    rich["unlock_nodes"] = json!([5571]);
    rich["unlock_ascendancy"] = json!("Oracle");
    // Since 1_0, other nodes have unlock constraints too, and keep the plain tooltip art.
    let mut plain = node(2, Some(7), 0, None);
    plain["unlock_nodes"] = json!([5571]);
    let tree = tree_with(&[rich, plain], &[])?;
    let graph = graph_of(&tree)?;
    let view = graph.nodes.first().ok_or("missing node")?;
    assert_eq!(
        view.reminder_text,
        ["(Recently refers to the past 4 seconds)"]
    );
    assert_eq!(view.flavour_text, ["Line one", "Line two"]);
    assert_eq!(view.unlock_ascendancy.as_deref(), Some("Oracle"));
    assert_eq!(view.unlock_nodes, [5571]);
    let json = serde_json::to_value(&graph)?;
    assert_eq!(
        json["nodes"][0]["flavour_text"],
        json!(["Line one", "Line two"])
    );
    assert_eq!(json["nodes"][0]["unlock_ascendancy"], json!("Oracle"));
    assert!(json["nodes"][1].get("unlock_ascendancy").is_none());
    assert_eq!(json["nodes"][1]["unlock_nodes"], json!([5571]));
    Ok(())
}

#[test]
fn the_view_marks_unsupported_lines_and_granted_skills() -> TestResult {
    let mut bundle = crate::tests::test_bundle_internal(Game::Poe1)?;
    let mut nodes = vec![node(11, Some(8), 0, None), node(12, Some(8), 2, None)];
    nodes[0]["stats"] = json!(["+40 to Intelligence", "Unreadable line of text"]);
    nodes[1]["stats"] = json!(["+1 to Strength"]);
    bundle.tree = tree_with(&nodes, &[])?;
    let graph = tree_graph_view(&bundle.tree, &bundle);
    let notable = graph
        .nodes
        .iter()
        .find(|node| node.id == 11)
        .ok_or("no node 11")?;
    assert_eq!(notable.unsupported_lines, [1]);
    assert_eq!(notable.granted_skills, []);
    Ok(())
}

#[test]
fn sends_the_ascendancies_and_bloodlines() -> TestResult {
    let mut tree = crate::tests::test_bundle_internal(Game::Poe1)?.tree;
    tree.alternate_ascendancies = serde_json::from_value(json!([
        {"id": 5, "upstream_id": "Oshabi", "name": "Oshabi Bloodline", "start_node": 3},
        {"id": 1, "upstream_id": "Warden", "name": "Warden of the Maji", "start_node": null}
    ]))?;
    assert_eq!(
        serde_json::to_value(&graph_of(&tree)?.ascendancies)?,
        json!([
            {"node_name": "Juggernaut", "name": "Juggernaut", "kind": "class",
             "class_name": "Marauder"},
            {"node_name": "Berserker", "name": "Berserker", "kind": "class",
             "class_name": "Marauder"},
            {"node_name": "Oshabi", "name": "Oshabi Bloodline", "kind": "bloodline", "id": 5,
             "legacy": false},
            {"node_name": "Warden", "name": "Warden of the Maji", "kind": "bloodline", "id": 1,
             "legacy": true}
        ])
    );
    Ok(())
}

/// The label, inner and outer radius, color, and `increased` flag of each jewel radius.
fn radius_summary(graph: &TreeGraphView) -> Vec<(&str, f64, f64, &str, bool)> {
    graph
        .jewel_radii
        .iter()
        .map(|radius| {
            let (label, color) = (radius.label.as_str(), radius.color.as_str());
            (label, radius.inner, radius.outer, color, radius.increased)
        })
        .collect()
}

#[test]
fn tree_viewport_data_sends_jewel_radii_from_bundle() -> TestResult {
    let fixture = crate::tests::DesktopFixture::new("radii")?;
    let state = crate::tests::workbench(&fixture);
    state.load_game_data(Game::Poe2, &fixture.write_game_data(Game::Poe2, "data")?)?;
    let poe2_graph = tree_viewport_data(&state, Game::Poe2)?.ok_or("missing PoE 2 tree graph")?;
    let poe2 = radius_summary(&poe2_graph);
    assert_eq!(poe2.len(), 16);
    assert_eq!(poe2.first(), Some(&("Small", 0.0, 840.0, "#bb6600", false)));
    assert_eq!(
        poe2.get(4),
        Some(&("Variable", 546.0, 798.0, "#d35400", false))
    );
    assert_eq!(
        poe2.last(),
        Some(&("Increased Very Large", 0.0, 1764.0, "#c100ff", true))
    );

    state.load_game_data(Game::Poe1, &fixture.write_game_data(Game::Poe1, "data")?)?;
    let poe1_graph = tree_viewport_data(&state, Game::Poe1)?.ok_or("missing PoE 1 tree graph")?;
    assert_eq!(
        radius_summary(&poe1_graph),
        [
            ("Small", 0.0, 960.0, "#bb6600", false),
            ("Medium", 0.0, 1440.0, "#66ffcc", false),
            ("Large", 0.0, 1800.0, "#2222cc", false),
            ("Very Large", 0.0, 2400.0, "#c100ff", false),
            ("Massive", 0.0, 2880.0, "#0b9300", false),
            ("Variable", 960.0, 1320.0, "#d35400", false),
            ("Variable", 1320.0, 1680.0, "#66ffcc", false),
            ("Variable", 1680.0, 2040.0, "#2222cc", false),
            ("Variable", 2040.0, 2400.0, "#c100ff", false),
            ("Variable", 2400.0, 2880.0, "#0b9300", false),
        ]
    );
    Ok(())
}
