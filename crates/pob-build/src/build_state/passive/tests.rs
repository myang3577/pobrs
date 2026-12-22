use pob_core::Game;
use pob_core::build_xml::TreeSpec;
use pob_data_gen::tree::PassiveTreeData;
use serde_json::{Value, json};

use crate::evaluate::active_spec;
use crate::{BuildError, BuildState, GameData};

pub(super) type TestResult = Result<(), Box<dyn std::error::Error>>;

pub(super) fn test_node(id: u32, name: &str, kind: &str, out: &[u32], stats: &[&str]) -> Value {
    json!({
        "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
        "id": id, "name": name, "kind": kind, "ascendancy_name": null,
        "class_start_index": null, "group_id": 1, "orbit": null, "orbit_index": null,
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

/// The active spec of the active build.
pub(super) fn spec(state: &BuildState) -> Result<&TreeSpec, &'static str> {
    active_spec(state.active_build().ok_or("no build")?).ok_or("no spec")
}

/// The allocated nodes of the active spec, in ascending order.
pub(super) fn sorted_nodes(state: &BuildState) -> Result<Vec<u32>, &'static str> {
    let mut nodes = spec(state)?.nodes.clone();
    nodes.sort_unstable();
    Ok(nodes)
}

/// A `PoE` 2 build of `class_name` (class 1) with the `nodes` and the inner XML of `<Overrides>`.
pub(super) fn poe2_build(class_name: &str, nodes: &str, overrides: &str) -> String {
    format!(
        "<PathOfBuilding2><Build level=\"20\" className=\"{class_name}\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"test\" classId=\"1\" nodes=\"{nodes}\">\
         <Overrides>{overrides}</Overrides></Spec></Tree></PathOfBuilding2>"
    )
}

pub(super) fn test_data(
    game: Game,
    version: &str,
    classes: &[Value],
    groups: &Value,
    nodes: &[Value],
) -> Result<GameData, Box<dyn std::error::Error>> {
    test_data_with_masteries(game, version, classes, groups, nodes, &json!({}))
}

pub(super) fn test_data_with_masteries(
    game: Game,
    version: &str,
    classes: &[Value],
    groups: &Value,
    nodes: &[Value],
    mastery_effects: &Value,
) -> Result<GameData, Box<dyn std::error::Error>> {
    let mut game_data = crate::tests::game_data(game)?;
    let attribute_options = match game {
        Game::Poe1 => json!([]),
        Game::Poe2 => pob_fixtures::poe2_attribute_options(),
    };
    let tree: PassiveTreeData = serde_json::from_value(json!({
        "game": game, "tree_version": version, "upstream_commit": "test",
        "classes": classes, "groups": groups, "nodes": nodes,
        "mastery_effects": mastery_effects, "attribute_options": attribute_options
    }))?;
    game_data.trees.insert(version.to_owned(), tree.clone());
    game_data.tree = tree;
    Ok(game_data)
}

/// `PoE 1` test data with one Marauder class that starts at node 1.
fn marauder_data(
    nodes: &[Value],
    mastery_effects: &Value,
) -> Result<GameData, Box<dyn std::error::Error>> {
    test_data_with_masteries(
        Game::Poe1,
        "test",
        &[test_class(1, "Marauder", 1, &[])],
        &json!([]),
        nodes,
        mastery_effects,
    )
}

fn chain_data() -> Result<GameData, Box<dyn std::error::Error>> {
    marauder_data(
        &[
            test_node(1, "Start", "class_start", &[2], &[]),
            test_node(2, "Step A", "normal", &[3], &["+10 to Strength"]),
            test_node(3, "Step B", "normal", &[4], &["+10 to Strength"]),
            test_node(4, "Step C", "notable", &[], &["+20 to maximum Life"]),
        ],
        &json!({}),
    )
}

#[test]
fn preview_node_toggle_reports_pruned_tail_in_removed_nodes() -> TestResult {
    let mut state = BuildState::new();
    state.load_game_data(chain_data()?);
    state.import_build(
        "<PathOfBuilding><Build level=\"10\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"test\" classId=\"1\" nodes=\"1,2,3,4\"/></Tree>\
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
    let mut state = BuildState::new();
    state.load_game_data(chain_data()?);
    state.import_build(
        "<PathOfBuilding><Build level=\"10\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"test\" classId=\"1\" nodes=\"1\"/></Tree>\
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
    let mut state = BuildState::new();
    state.load_game_data(chain_data()?);
    state.import_build(
        "<PathOfBuilding><Build level=\"10\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"test\" classId=\"1\" nodes=\"1\"/></Tree>\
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

const MASTERY_BUILD: &str = "<PathOfBuilding><Build level=\"10\" className=\"Marauder\"/>\
     <Tree activeSpec=\"1\"><Spec treeVersion=\"test\" classId=\"1\" nodes=\"1,2,3\" \
     masteryEffects=\"{3,102}\"/></Tree></PathOfBuilding>";

fn mastery_node(id: u32, name: &str) -> Value {
    let mut node = test_node(id, name, "mastery", &[], &[]);
    node["mastery_effect_ids"] = json!([101, 102]);
    node
}

fn mastery_state() -> Result<BuildState, Box<dyn std::error::Error>> {
    let game_data = marauder_data(
        &[
            test_node(1, "Start", "class_start", &[2], &[]),
            test_node(2, "Step", "normal", &[3, 4], &["+10 to Strength"]),
            mastery_node(3, "Life Mastery"),
            mastery_node(4, "Other Mastery"),
        ],
        &json!({"101": ["+50 to maximum Life"], "102": ["+30 to Strength"]}),
    )?;
    let mut state = BuildState::new();
    state.load_game_data(game_data);
    state.import_build(MASTERY_BUILD)?;
    Ok(state)
}

#[test]
fn preview_mastery_effect_reports_deltas_without_mutating_the_build() -> TestResult {
    let state = mastery_state()?;
    let doc_before = state.active_build_ref()?.clone();
    let output_before = state.cached_active_output();
    assert!(!state.can_undo());

    let swap = state.preview_mastery_effect(3, 101)?;
    assert_eq!(swap.node_id, 3);
    assert!(swap.allocated);
    assert_eq!(swap.removed_nodes, [] as [u32; 0]);
    let life = swap
        .deltas
        .iter()
        .find(|delta| delta.stat == "Life")
        .ok_or("missing Life delta")?;
    assert!(life.delta > 0.0, "{life:?}");

    // An unallocated mastery is allocated in the preview only.
    let unallocated = state.preview_mastery_effect(4, 101)?;
    assert!(unallocated.deltas.iter().any(|delta| delta.stat == "Life"));

    assert_eq!(state.active_build_ref()?, &doc_before);
    assert_eq!(doc_before.specs[0].mastery_effects, vec![(3, 102)]);
    assert_eq!(state.cached_active_output(), output_before);
    assert!(!state.can_undo());
    Ok(())
}

#[test]
fn preview_mastery_effect_same_active_effect_short_circuits_empty() -> TestResult {
    let state = mastery_state()?;
    let preview = state.preview_mastery_effect(3, 102)?;
    assert_eq!(preview.node_id, 3);
    assert!(preview.allocated);
    assert_eq!(preview.removed_nodes, [] as [u32; 0]);
    assert_eq!(preview.deltas, []);
    Ok(())
}

#[test]
fn preview_mastery_effect_rejects_invalid_targets() -> TestResult {
    let state = mastery_state()?;
    assert!(matches!(
        state.preview_mastery_effect(999, 101),
        Err(BuildError::NotFound(_))
    ));
    assert!(matches!(
        state.preview_mastery_effect(2, 101),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        state.preview_mastery_effect(3, 999),
        Err(BuildError::InvalidInput(_))
    ));
    // Effect 102 is already active on allocated mastery 3.
    assert!(matches!(
        state.preview_mastery_effect(4, 102),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        BuildState::new().preview_mastery_effect(3, 101),
        Err(BuildError::NoActiveBuild)
    ));
    let mut no_game_data = BuildState::new();
    no_game_data.import_build(MASTERY_BUILD)?;
    assert!(matches!(
        no_game_data.preview_mastery_effect(3, 101),
        Err(BuildError::GameDataNotLoaded(_))
    ));
    Ok(())
}

#[test]
fn reset_tree_keeps_start_nodes_and_tattoos_and_undoes_in_one_step() -> TestResult {
    let mut state = mastery_state()?;
    state.active_build_mut()?.specs[0]
        .overrides
        .push(pob_core::build_xml::NodeOverride {
            node_id: 2,
            name: Some("Tattoo".to_owned()),
            icon: None,
            active_effect_image: None,
            lines: vec!["+12 to Strength".to_owned()],
            unmodeled: pob_core::build_xml::Unmodeled::default(),
        });
    state.active_build_mut()?.specs[0].sockets.insert(2, 7);
    let before = state.active_build_ref()?.clone();

    state.reset_tree()?;
    let spec = &state.active_build_ref()?.specs[0];
    assert_eq!(spec.nodes, [1]);
    assert_eq!(spec.mastery_effects, []);
    assert_eq!(spec.overrides, before.specs[0].overrides);
    assert_eq!(spec.sockets, before.specs[0].sockets);
    assert_eq!(
        state.allocation_counts(None)?.map(|counts| counts.points),
        Some(0)
    );

    state.undo()?;
    assert_eq!(state.active_build_ref()?, &before);
    state.redo()?;
    assert_eq!(state.active_build_ref()?.specs[0].nodes, [1]);
    Ok(())
}

#[test]
fn reset_tree_needs_a_build_and_its_game_data() -> TestResult {
    assert!(matches!(
        BuildState::new().reset_tree(),
        Err(BuildError::NoActiveBuild)
    ));
    let mut state = BuildState::new();
    state.import_build(MASTERY_BUILD)?;
    assert!(matches!(
        state.reset_tree(),
        Err(BuildError::GameDataNotLoaded(Game::Poe1))
    ));
    assert!(!state.can_undo());
    Ok(())
}
