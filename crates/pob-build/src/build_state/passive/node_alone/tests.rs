//! Tests for the stat change of one passive node without its path or dependent nodes.

use serde_json::{Value, json};

use crate::tests::edit::{state_with, tree_data};
use crate::{BuildError, BuildState, NodeDiffPreview};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn named_node(id: u32, name: &str, kind: &str, edges: &[u32], stats: &[&str]) -> Value {
    json!({
        "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
        "id": id, "name": name, "kind": kind,
        "ascendancy_name": null, "out_edges": edges, "in_edges": [], "stats": stats,
        "grant_passive_points": 0
    })
}

fn node(id: u32, kind: &str, edges: &[u32], stats: &[&str]) -> Value {
    named_node(id, &format!("Node {id}"), kind, edges, stats)
}

fn simple_tree(game: &str, version: &str, class: &str, nodes: &[Value]) -> Value {
    json!({
        "game": game, "tree_version": version, "upstream_commit": "t", "groups": [],
        "mastery_effects": {},
        "classes": [{"id": 1, "name": class, "base_str": 20, "base_dex": 10,
                     "base_int": 10, "start_node": 1, "ascendancies": []}],
        "nodes": nodes
    })
}

fn anointed_build_xml(root: &str, class: &str, version: &str, notable: &str) -> String {
    format!(
        r#"<{root}><Build level="10" className="{class}"/>
<Tree activeSpec="1"><Spec classId="1" treeVersion="{version}" nodes="1"/></Tree>
<Items activeItemSet="1">
  <Item id="1">Rarity: RARE
Test Amulet
Amber Amulet
Implicits: 1
Allocates {notable}</Item>
  <ItemSet id="1"><Slot name="Amulet" itemId="1"/></ItemSet>
</Items></{root}>"#
    )
}

/// A chain from the class start: 1 - 2 - 3, where 2 and 3 each give 10 Strength.
fn state(nodes: &str) -> Result<BuildState, Box<dyn std::error::Error>> {
    let tree = simple_tree(
        "poe1",
        "3_30",
        "Marauder",
        &[
            node(1, "class_start", &[2], &[]),
            node(2, "normal", &[3], &["+10 to Strength"]),
            node(3, "normal", &[], &["+10 to Strength"]),
        ],
    );
    let mut state = state_with(&format!(
        r#"<PathOfBuilding><Build level="10" className="Marauder"/>
<Tree activeSpec="1"><Spec classId="1" treeVersion="3_30" nodes="{nodes}"/></Tree></PathOfBuilding>"#
    ))?;
    state.load_game_data(tree_data(tree)?);
    Ok(state)
}

fn strength_change(preview: &NodeDiffPreview) -> Option<f64> {
    let delta = preview.deltas.iter().find(|delta| delta.stat == "Str")?;
    Some(delta.after - delta.before)
}

#[test]
fn allocating_a_node_alone_skips_its_path() -> TestResult {
    let state = state("1")?;
    let alone = state.preview_node_alone(3, 0)?;
    assert!(alone.allocated);
    assert_eq!(alone.removed_nodes, [] as [u32; 0]);
    assert_eq!(strength_change(&alone), Some(10.0));
    // The path preview also counts node 2.
    let path = state.preview_nodes_allocation(&[2, 3], 0)?;
    assert_eq!(strength_change(&path), Some(20.0));
    Ok(())
}

#[test]
fn unallocating_a_node_alone_keeps_its_dependent_nodes() -> TestResult {
    let state = state("1,2,3")?;
    let alone = state.preview_node_alone(2, 0)?;
    assert!(!alone.allocated);
    assert_eq!(alone.removed_nodes, [] as [u32; 0]);
    assert_eq!(strength_change(&alone), Some(-10.0));
    // The toggle preview also removes node 3, which depends on node 2.
    let toggle = state.preview_node_toggle(2, 0)?;
    assert_eq!(strength_change(&toggle), Some(-20.0));
    Ok(())
}

#[test]
fn node_alone_rejects_unknown_nodes_and_missing_data() -> TestResult {
    assert!(matches!(
        state("1")?.preview_node_alone(99, 0),
        Err(BuildError::NotFound(_))
    ));
    let without_data = state_with(
        r#"<PathOfBuilding><Build level="10" className="Marauder"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree></PathOfBuilding>"#,
    )?;
    assert!(matches!(
        without_data.preview_node_alone(1, 0),
        Err(BuildError::GameDataNotLoaded(_))
    ));
    Ok(())
}

#[test]
fn preview_node_toggle_reports_granted_node_removal_for_poe1_anoint() -> TestResult {
    let tree = simple_tree(
        "poe1",
        "3_30",
        "Marauder",
        &[
            node(1, "class_start", &[2], &[]),
            node(2, "normal", &[3], &["+10 to Strength"]),
            named_node(3, "Beef", "notable", &[], &["+30 to Strength"]),
        ],
    );
    let xml = anointed_build_xml("PathOfBuilding", "Marauder", "3_30", "Beef");
    let mut state = state_with(&xml)?;
    state.load_game_data(tree_data(tree)?);

    let preview = state.preview_node_toggle(3, 0)?;
    assert!(preview.granted);
    assert!(!preview.allocated);
    assert_eq!(preview.removed_nodes, [] as [u32; 0]);
    assert_eq!(strength_change(&preview), Some(-30.0));

    // When the node is also allocated on the tree, tree unallocation takes precedence.
    state.allocate_passive_nodes(&[2, 3], 0)?;
    let allocated_preview = state.preview_node_toggle(3, 0)?;
    assert!(!allocated_preview.granted);
    assert!(!allocated_preview.allocated);
    Ok(())
}

#[test]
fn preview_node_toggle_reports_granted_node_removal_for_poe2_instill() -> TestResult {
    let tree = simple_tree(
        "poe2",
        "1_0",
        "Warrior",
        &[
            node(1, "class_start", &[2], &[]),
            named_node(2, "Beef", "notable", &[], &["+25 to Strength"]),
        ],
    );
    let xml = anointed_build_xml("PathOfBuilding2", "Warrior", "1_0", "Beef");
    let mut game_data = crate::tests::game_data(pob_core::Game::Poe2)?;
    game_data.tree = serde_json::from_value(tree)?;
    game_data
        .trees
        .insert("1_0".to_owned(), game_data.tree.clone());
    let mut state = state_with(&xml)?;
    state.load_game_data(game_data);

    let preview = state.preview_node_toggle(2, 0)?;
    assert!(preview.granted);
    assert!(!preview.allocated);
    assert_eq!(preview.removed_nodes, [] as [u32; 0]);
    assert_eq!(strength_change(&preview), Some(-25.0));
    Ok(())
}
