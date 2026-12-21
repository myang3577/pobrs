//! Tests of the tree graph.

mod art;
mod atlas;
mod choices;
mod cluster;
mod from_tree;
mod poe2_atlas;

use pob_core::Game;
use pob_data_gen::tree::PassiveTreeData;
use serde_json::{Value, json};

use super::TreeGraph;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A normal node of the tree data in `group` on `orbit`, at slot 0.
fn node_json(id: u32, group: Option<u32>, orbit: u32, ascendancy: Option<&str>) -> Value {
    let slot = group.map(|_| (orbit, 0));
    json!({
        "id": id,
        "name": format!("N{id}"),
        "kind": "normal",
        "group_id": group,
        "orbit": slot.map(|(orbit, _)| orbit),
        "orbit_index": slot.map(|(_, index)| index),
        "ascendancy_name": ascendancy,
        "class_start_index": null,
        "stats": [],
        "in_edges": [],
        "out_edges": [],
        "mastery_effect_ids": [],
        "unlock_nodes": [],
        "grant_passive_points": 0,
        "free_allocate": false,
    })
}

/// The ends of the `edges` at node `id`: the other end of each edge whose `end` is `id`.
fn linked(edges: &[(u32, u32)], id: Option<u64>, end: fn(&(u32, u32)) -> (u32, u32)) -> Value {
    let others: Vec<u32> = edges
        .iter()
        .map(end)
        .filter(|&(at, _)| id == Some(u64::from(at)))
        .map(|(_, other)| other)
        .collect();
    json!(others)
}

/// The tree data of `nodes` with the `edges`, and the groups 7 at (100, 200) and 8 at
/// (900, 1800).
fn tree_json(game: Game, mut nodes: Vec<Value>, edges: &[(u32, u32)]) -> Value {
    for entry in &mut nodes {
        let id = entry["id"].as_u64();
        entry["out_edges"] = linked(edges, id, |&(from, to)| (from, to));
        entry["in_edges"] = linked(edges, id, |&(from, to)| (to, from));
    }
    let group =
        |id: u32, at: f64| json!({"id": id, "x": at, "y": at * 2.0, "orbits": [0, 2], "nodes": []});
    json!({
        "game": game,
        "tree_version": "test",
        "upstream_commit": "test",
        "classes": [],
        "groups": [group(7, 100.0), group(8, 900.0)],
        "nodes": nodes,
        "mastery_effects": {},
    })
}

/// The graph of the tree data `value`.
fn graph_of(value: Value) -> Result<TreeGraph, serde_json::Error> {
    let tree: PassiveTreeData = serde_json::from_value(value)?;
    Ok(TreeGraph::from_tree(&tree))
}

/// The ids of the nodes, in graph order.
fn ids(graph: &TreeGraph) -> Vec<u32> {
    graph.nodes().iter().map(|node| node.id).collect()
}

/// The ends of the edges, in graph order.
fn pairs(graph: &TreeGraph) -> Vec<(u32, u32)> {
    graph
        .edges()
        .iter()
        .map(|edge| (edge.from, edge.to))
        .collect()
}
