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
fn same_group_and_orbit_edges_become_arcs_around_the_group_centre() -> TestResult {
    let tree = tree_with(
        &[node(2, Some(7), 2, None), node(1, Some(7), 2, None)],
        &[[2, 1]],
    )?;
    let graph = tree_graph_view(&tree);
    assert_eq!(graph.edges, vec![[1, 2]]);
    assert_eq!(
        graph.arcs,
        vec![TreeArcView {
            from: 1,
            to: 2,
            x: 100.0,
            y: 200.0,
            radius: 162.0
        }]
    );
    Ok(())
}

#[test]
fn straight_edges_have_no_arc() -> TestResult {
    let tree = tree_with(
        &[
            node(1, Some(7), 2, None),
            node(2, Some(8), 2, None),
            node(3, Some(7), 0, None),
            node(4, Some(7), 0, None),
            node(5, Some(7), 2, Some("Juggernaut")),
        ],
        &[[1, 2], [3, 4], [1, 5]],
    )?;
    let graph = tree_graph_view(&tree);
    assert_eq!(graph.edges.len(), 3);
    assert!(graph.arcs.is_empty(), "{:?}", graph.arcs);
    Ok(())
}

#[test]
fn hides_poe1_child_expansion_sockets_from_static_graph() -> TestResult {
    let tree = tree_with(
        &[
            node(1, Some(7), 0, None),
            node(2491, Some(7), 1, None),
            node(10532, Some(7), 2, None),
        ],
        &[[1, 2491], [2491, 10532]],
    )?;
    let graph = tree_graph_view(&tree);
    let ids: Vec<u32> = graph.nodes.iter().map(|n| n.id).collect();
    assert_eq!(ids, vec![1, 2491]);
    assert_eq!(graph.edges, vec![[1, 2491]]);
    Ok(())
}

#[test]
fn flags_only_poe1_outer_expansion_sockets() -> TestResult {
    let mut tree = tree_with(
        &[node(1, Some(7), 0, None), node(2491, Some(7), 1, None)],
        &[[1, 2491]],
    )?;
    let poe1_json = serde_json::to_value(tree_graph_view(&tree))?;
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
    let poe2_json = serde_json::to_value(tree_graph_view(&tree))?;
    let poe2_nodes = poe2_json["nodes"].as_array().ok_or("missing nodes")?;
    assert_eq!(flag(poe2_nodes, 2491), Some(None));
    Ok(())
}

#[test]
fn omits_empty_visual_metadata_in_json() -> TestResult {
    let minimal = tree_with(&[node(1, Some(7), 0, None)], &[])?;
    let minimal_graph = tree_graph_view(&minimal);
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
    let graph = tree_graph_view(&tree);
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

fn tree_with_visual_metadata() -> Result<PassiveTreeData, serde_json::Error> {
    serde_json::from_value(json!({
        "mastery_effects": {},
        "game": "poe1", "tree_version": "3_30", "upstream_commit": "test",
        "classes": [{
            "id": 1, "name": "Monk", "base_str": 10, "base_dex": 20, "base_int": 20,
            "start_node": 1,
            "background": {
                "x": 0.0, "y": 0.0, "width": 1500.0, "height": 1500.0, "image": "ClassesMonk"
            },
            "ascendancies": [{
                "id": "Invoker", "name": "Invoker",
                "background": {
                    "x": 1200.0, "y": -600.0, "width": 1500.0, "height": 1500.0,
                    "image": "ClassesInvoker"
                }
            }]
        }],
        "groups": [
            {
                "id": 7, "x": 100.0, "y": 200.0, "orbits": [0, 1], "nodes": [1],
                "background": { "image": "PSGroupBackground3", "is_half_image": true }
            },
            {
                "id": 99, "x": 500.0, "y": 600.0, "orbits": [0], "nodes": [10532],
                "background": { "image": "PSGroupBackground1", "is_half_image": false }
            }
        ],
        "nodes": [
            {
                "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
                "id": 1, "name": "Life Mastery", "kind": "mastery",
                "ascendancy_name": "Invoker", "class_start_index": null,
                "group_id": 7, "orbit": 0, "orbit_index": 0,
                "out_edges": [], "in_edges": [], "stats": [], "grant_passive_points": 0,
                "icon": "Art/2DArt/SkillIcons/passives/life.png",
                "inactive_icon": "Art/2DArt/SkillIcons/passives/life_inactive.png",
                "active_icon": "Art/2DArt/SkillIcons/passives/life_active.png",
                "active_effect_image": "Art/2DArt/UIImages/InGame/LifeMasteryEffect.png",
                "contain_jewel_socket": true,
                "connection_art": "CharacterPlanned",
                "node_overlay": {
                    "alloc": "AscendancyFrameNormalAllocated",
                    "path": "AscendancyFrameNormalCanAllocate",
                    "unalloc": "AscendancyFrameNormalUnallocated"
                }
            },
            {
                "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
                "id": 10532, "name": "Hidden Child Socket", "kind": "jewel_socket",
                "ascendancy_name": null, "class_start_index": null,
                "group_id": 99, "orbit": 0, "orbit_index": 0,
                "out_edges": [], "in_edges": [], "stats": [], "grant_passive_points": 0
            }
        ]
    }))
}

#[test]
fn populates_visual_metadata_and_excludes_hidden_group_backgrounds() -> TestResult {
    let rich = tree_with_visual_metadata()?;
    let graph = tree_graph_view(&rich);
    assert_eq!(graph.nodes.len(), 1);
    let first = &graph.nodes[0];
    assert_eq!(
        first.icon.as_deref(),
        Some("Art/2DArt/SkillIcons/passives/life.png")
    );
    assert_eq!(
        first.inactive_icon.as_deref(),
        Some("Art/2DArt/SkillIcons/passives/life_inactive.png")
    );
    assert_eq!(
        first.active_icon.as_deref(),
        Some("Art/2DArt/SkillIcons/passives/life_active.png")
    );
    assert_eq!(
        first.active_effect_image.as_deref(),
        Some("Art/2DArt/UIImages/InGame/LifeMasteryEffect.png")
    );
    assert_eq!(
        first
            .node_overlay
            .as_ref()
            .map(|overlay| overlay.alloc.as_str()),
        Some("AscendancyFrameNormalAllocated")
    );
    assert!(first.contain_jewel_socket);
    assert_eq!(first.connection_art.as_deref(), Some("CharacterPlanned"));
    assert_eq!(first.ascendancy_name.as_deref(), Some("Invoker"));
    assert_eq!(
        graph.group_backgrounds,
        vec![TreeGroupBackgroundView {
            x: 100.0,
            y: 200.0,
            image: "PSGroupBackground3".to_owned(),
            is_half_image: true,
        }]
    );
    assert_eq!(
        graph.class_backgrounds,
        vec![
            TreeClassBackgroundView {
                class_name: "Monk".to_owned(),
                ascendancy_name: None,
                x: 0.0,
                y: 0.0,
                width: 1500.0,
                height: 1500.0,
                image: "ClassesMonk".to_owned(),
            },
            TreeClassBackgroundView {
                class_name: "Monk".to_owned(),
                ascendancy_name: Some("Invoker".to_owned()),
                x: 1200.0,
                y: -600.0,
                width: 1500.0,
                height: 1500.0,
                image: "ClassesInvoker".to_owned(),
            },
        ]
    );
    Ok(())
}

#[test]
fn omits_edges_between_class_start_and_ascendancy_nodes() -> Result<(), Box<dyn std::error::Error>>
{
    let tree: PassiveTreeData = serde_json::from_value(json!({
        "mastery_effects": {},
        "game": "poe1", "tree_version": "3_30", "upstream_commit": "test",
        "classes": [],
        "groups": [
            { "id": 1, "x": 0.0, "y": 0.0, "orbits": [0, 1], "nodes": [1, 2] },
            { "id": 2, "x": 500.0, "y": 0.0, "orbits": [0, 1], "nodes": [3, 4] }
        ],
        "nodes": [
            {
                "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
                "id": 1, "name": "Marauder", "kind": "class_start",
                "ascendancy_name": null, "class_start_index": 1,
                "group_id": 1, "orbit": 0, "orbit_index": 0,
                "out_edges": [2, 3], "in_edges": [], "stats": [], "grant_passive_points": 0
            },
            {
                "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
                "id": 2, "name": "Life", "kind": "normal",
                "ascendancy_name": null, "class_start_index": null,
                "group_id": 1, "orbit": 1, "orbit_index": 0,
                "out_edges": [], "in_edges": [1, 4], "stats": [], "grant_passive_points": 0
            },
            {
                "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
                "id": 3, "name": "Juggernaut", "kind": "ascendancy_start",
                "ascendancy_name": "Juggernaut", "class_start_index": null,
                "group_id": 2, "orbit": 0, "orbit_index": 0,
                "out_edges": [4], "in_edges": [1], "stats": [], "grant_passive_points": 0
            },
            {
                "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
                "id": 4, "name": "Path of the Marauder", "kind": "notable",
                "ascendancy_name": "Juggernaut", "class_start_index": null,
                "group_id": 2, "orbit": 1, "orbit_index": 0,
                "out_edges": [2], "in_edges": [3], "stats": [], "grant_passive_points": 0
            }
        ]
    }))?;
    let graph = tree_graph_view(&tree);
    // ClassStart -> AscendancyStart (1-3) is omitted; main-tree, intra-ascendancy, and
    // cross-tree notable jump edges remain in the logical graph.
    assert_eq!(graph.edges, vec![[1, 2], [2, 4], [3, 4]]);
    Ok(())
}

#[test]
fn the_view_marks_unsupported_lines_and_granted_skills() -> TestResult {
    let mut bundle = crate::tests::test_bundle_internal(Game::Poe1)?;
    let mut nodes = vec![node(11, Some(8), 0, None), node(12, Some(8), 2, None)];
    nodes[0]["stats"] = json!(["+40 to Intelligence", "Unreadable line of text"]);
    nodes[1]["stats"] = json!(["+1 to Strength"]);
    bundle.tree = tree_with(&nodes, &[])?;
    let mut graph = tree_graph_view(&bundle.tree);
    add_text_tooltips(&mut graph.nodes, &bundle);
    let notable = graph
        .nodes
        .iter()
        .find(|node| node.id == 11)
        .ok_or("no node 11")?;
    assert_eq!(notable.unsupported_lines, [1]);
    assert_eq!(notable.granted_skills, []);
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
