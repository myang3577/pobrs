//! The art of the nodes, the backgrounds, the image-only nodes, and the ascendancies.

use pob_core::Game;
use serde_json::json;

use super::{TestResult, graph_of, ids, node_json, tree_json};
use crate::geometry::{Point, Size};
use crate::layout::{Ascendancy, AscendancyOwner, ClassBackground, GroupBackground, NodeStyle};

#[test]
fn keeps_the_art_of_nodes_and_leaves_out_the_backgrounds_of_hidden_groups() -> TestResult {
    let mut mastery = node_json(1, Some(7), 0, Some("Invoker"));
    for (key, value) in [
        ("kind", json!("mastery")),
        ("icon", json!("passives/life.png")),
        ("inactive_icon", json!("passives/life_inactive.png")),
        ("active_icon", json!("passives/life_active.png")),
        ("active_effect_image", json!("InGame/LifeMasteryEffect.png")),
        ("contain_jewel_socket", json!(true)),
        ("connection_art", json!("CharacterPlanned")),
        (
            "node_overlay",
            json!({
                "alloc": "AscendancyFrameNormalAllocated",
                "path": "AscendancyFrameNormalCanAllocate",
                "unalloc": "AscendancyFrameNormalUnallocated"
            }),
        ),
    ] {
        mastery[key] = value;
    }
    let mut hidden_socket = node_json(10_532, Some(8), 0, None);
    hidden_socket["kind"] = json!("jewel_socket");
    let mut tree = tree_json(Game::Poe1, vec![mastery, hidden_socket], &[]);
    let background = |x: f64, y: f64, image: &str| json!({"x": x, "y": y, "width": 1500.0, "height": 1500.0, "image": image});
    tree["classes"] = json!([{
        "id": 1, "name": "Monk", "base_str": 10, "base_dex": 20, "base_int": 20,
        "start_node": 1, "background": background(0.0, 0.0, "ClassesMonk"),
        "ascendancies": [{
            "id": "Invoker", "name": "Invoker",
            "background": background(1200.0, -600.0, "ClassesInvoker")
        }]
    }]);
    tree["groups"][0]["background"] = json!({"image": "PSGroupBackground3", "is_half_image": true});
    tree["groups"][1]["background"] =
        json!({"image": "PSGroupBackground1", "is_half_image": false});
    let graph = graph_of(tree)?;

    assert_eq!(ids(&graph), [1]);
    let node = graph.node(1).ok_or("no node 1")?;
    assert_eq!(node.kind, NodeStyle::Mastery);
    assert_eq!(node.icon.as_deref(), Some("passives/life.png"));
    assert_eq!(
        node.inactive_icon.as_deref(),
        Some("passives/life_inactive.png")
    );
    assert_eq!(
        node.active_icon.as_deref(),
        Some("passives/life_active.png")
    );
    assert_eq!(
        node.active_effect_image.as_deref(),
        Some("InGame/LifeMasteryEffect.png")
    );
    let overlay = node.node_overlay.as_ref().ok_or("no node overlay")?;
    assert_eq!(overlay.alloc, "AscendancyFrameNormalAllocated");
    assert!(node.contain_jewel_socket);
    assert_eq!(node.connection_art.as_deref(), Some("CharacterPlanned"));
    assert_eq!(node.ascendancy_name.as_deref(), Some("Invoker"));
    assert_eq!(
        graph.group_backgrounds(),
        [GroupBackground {
            center: Point::new(100.0, 200.0),
            image: "PSGroupBackground3".to_owned(),
            is_half_image: true,
        }]
    );
    let class_background = |ascendancy_name: Option<&str>, center, image: &str| ClassBackground {
        class_name: "Monk".to_owned(),
        ascendancy_name: ascendancy_name.map(str::to_owned),
        center,
        size: Size::new(1500.0, 1500.0),
        image: image.to_owned(),
        flavour: None,
    };
    assert_eq!(
        graph.class_backgrounds(),
        [
            class_background(None, Point::new(0.0, 0.0), "ClassesMonk"),
            class_background(
                Some("Invoker"),
                Point::new(1200.0, -600.0),
                "ClassesInvoker"
            ),
        ]
    );
    Ok(())
}

#[test]
fn places_image_nodes_on_their_group_orbit() -> TestResult {
    let mut tree = tree_json(Game::Poe2, Vec::new(), &[]);
    let image = |id: u32, orbit: u32, unlock_nodes: &[u32]| {
        json!({
            "id": id, "group_id": 7, "orbit": orbit, "orbit_index": 0,
            "image": format!("Art/{id}.png"), "unlock_nodes": unlock_nodes,
        })
    };
    tree["image_nodes"] = json!([image(9, 0, &[]), image(10, 1, &[5571])]);
    let graph = graph_of(tree)?;
    let placed: Vec<_> = graph
        .image_nodes()
        .iter()
        .map(|node| {
            (
                node.position,
                node.image.as_str(),
                node.unlock_nodes.clone(),
            )
        })
        .collect();
    assert_eq!(
        placed,
        [
            (Point::new(100.0, 200.0), "Art/9.png", Vec::new()),
            // Slot 0 of orbit 1 is straight above the group center.
            (Point::new(100.0, 118.0), "Art/10.png", vec![5571]),
        ]
    );
    Ok(())
}

#[test]
fn lists_the_ascendancies_of_the_classes_then_the_bloodlines_by_name() -> TestResult {
    let mut tree = tree_json(Game::Poe1, Vec::new(), &[]);
    tree["classes"] = json!([{
        "id": 1, "name": "Marauder", "base_str": 32, "base_dex": 14, "base_int": 14,
        "start_node": null,
        "ascendancies": [
            {"id": "Juggernaut", "name": "Juggernaut"},
            {"id": "Berserker", "name": "Berserker", "node_ascendancy": "Berserker2"}
        ]
    }]);
    tree["alternate_ascendancies"] = json!([
        {"id": 2, "upstream_id": "Warden", "name": "Warden of the Maji", "start_node": null},
        {"id": 1, "upstream_id": "Aul", "name": "Aul Bloodline", "start_node": null}
    ]);
    let graph = graph_of(tree)?;
    let class = |node_name: &str, name: &str| Ascendancy {
        node_name: node_name.to_owned(),
        name: name.to_owned(),
        owner: AscendancyOwner::Class("Marauder".to_owned()),
    };
    let bloodline = |node_name: &str, name: &str, id, legacy| Ascendancy {
        node_name: node_name.to_owned(),
        name: name.to_owned(),
        owner: AscendancyOwner::Bloodline { id, legacy },
    };
    assert_eq!(
        graph.ascendancies(),
        [
            class("Juggernaut", "Juggernaut"),
            class("Berserker2", "Berserker"),
            bloodline("Aul", "Aul Bloodline", 1, false),
            bloodline("Warden", "Warden of the Maji", 2, true),
        ]
    );
    Ok(())
}
