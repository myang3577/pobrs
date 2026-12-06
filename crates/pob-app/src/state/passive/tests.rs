use pob_core::Game;
use pob_data_gen::tree::PassiveTreeData;
use serde_json::{Value, json};

use crate::{AppState, GameBundle};

pub(super) type TestResult = Result<(), Box<dyn std::error::Error>>;

pub(super) fn test_node(id: u32, name: &str, kind: &str, out: &[u32], stats: &[&str]) -> Value {
    json!({
        "id": id, "name": name, "kind": kind, "ascendancy_name": null,
        "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
        "out_edges": out, "in_edges": [], "stats": stats, "grant_passive_points": 0
    })
}

pub(super) fn asc_node(id: u32, name: &str, kind: &str, asc: &str, out: &[u32]) -> Value {
    let mut node = test_node(id, name, kind, out, &[]);
    node["ascendancy_name"] = json!(asc);
    node
}

pub(super) fn test_class(id: u32, name: &str, start_node: u32, ascendancies: &[&str]) -> Value {
    let ascs: Vec<Value> = ascendancies
        .iter()
        .map(|asc| json!({"id": asc, "name": asc}))
        .collect();
    json!({
        "id": id, "name": name, "base_str": 15, "base_dex": 15, "base_int": 15,
        "start_node": start_node, "ascendancies": ascs
    })
}

pub(super) fn test_bundle(
    game: Game,
    version: &str,
    classes: &[Value],
    groups: &Value,
    nodes: &[Value],
) -> Result<GameBundle, Box<dyn std::error::Error>> {
    test_bundle_with_masteries(game, version, classes, groups, nodes, &json!({}))
}

pub(super) fn test_bundle_with_masteries(
    game: Game,
    version: &str,
    classes: &[Value],
    groups: &Value,
    nodes: &[Value],
    mastery_effects: &Value,
) -> Result<GameBundle, Box<dyn std::error::Error>> {
    let mut bundle = crate::tests::bundle(game)?;
    let tree: PassiveTreeData = serde_json::from_value(json!({
        "game": game, "tree_version": version, "upstream_commit": "test",
        "classes": classes, "groups": groups, "nodes": nodes,
        "mastery_effects": mastery_effects
    }))?;
    bundle.trees.insert(version.to_owned(), tree.clone());
    bundle.tree = tree;
    Ok(bundle)
}

fn chain_bundle() -> Result<GameBundle, Box<dyn std::error::Error>> {
    test_bundle(
        Game::Poe1,
        "test",
        &[test_class(1, "Marauder", 1, &[])],
        &json!([]),
        &[
            test_node(1, "Start", "class_start", &[2], &[]),
            test_node(2, "Step A", "normal", &[3], &["+10 to Strength"]),
            test_node(3, "Step B", "normal", &[4], &["+10 to Strength"]),
            test_node(4, "Step C", "notable", &[], &["+20 to maximum Life"]),
        ],
    )
}

#[test]
fn preview_node_toggle_reports_pruned_tail_in_removed_nodes() -> TestResult {
    let mut state = AppState::new();
    state.load_bundle(chain_bundle()?);
    state.import_build(
        "<PathOfBuilding><Build level=\"10\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1,2,3,4\"/></Tree>\
         </PathOfBuilding>",
    )?;

    let preview = state.preview_node_toggle(2, 0)?;
    assert!(!preview.allocated);
    assert_eq!(preview.node_id, 2);
    assert_eq!(preview.removed_nodes, vec![2, 3, 4]);

    let leaf_preview = state.preview_node_toggle(4, 0)?;
    assert_eq!(leaf_preview.removed_nodes, vec![4]);
    Ok(())
}

#[test]
fn preview_allocation_reports_empty_removed_nodes() -> TestResult {
    let mut state = AppState::new();
    state.load_bundle(chain_bundle()?);
    state.import_build(
        "<PathOfBuilding><Build level=\"10\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1\"/></Tree>\
         </PathOfBuilding>",
    )?;

    let single = state.preview_node_toggle(2, 0)?;
    assert!(single.allocated);
    assert_eq!(single.removed_nodes, Vec::<u32>::new());

    let path = state.preview_nodes_allocation(&[2, 3, 4], 0)?;
    assert!(path.allocated);
    assert_eq!(path.node_id, 4);
    assert_eq!(path.removed_nodes, Vec::<u32>::new());
    Ok(())
}

#[test]
fn passive_preview_reuses_the_current_build_output_after_edits() -> TestResult {
    let mut state = AppState::new();
    state.load_bundle(chain_bundle()?);
    state.import_build(
        "<PathOfBuilding><Build level=\"10\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1\"/></Tree>\
         </PathOfBuilding>",
    )?;
    let before = state
        .cached_active_output()
        .ok_or("import did not cache output")?;
    state.preview_node_toggle(4, 0)?;
    assert_eq!(state.cached_active_output(), Some(before.clone()));

    state.allocate_passive_nodes(&[2, 3, 4], 0)?;
    assert!(state.cached_active_output().is_none());
    state.preview_nodes_allocation(&[4], 0)?;
    let after = state
        .cached_active_output()
        .ok_or("preview did not cache output")?;
    assert_ne!(before, after);
    assert_eq!(state.evaluate_active_build()?, Some(after));
    Ok(())
}
