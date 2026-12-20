//! Tests for the conversion of tree specs to another tree version and for the version list.

use pob_core::Game;
use pob_core::build_xml::TreeSpec;
use serde_json::{Value, json};

use super::{TreeVersionOption, TreeVersions, tree_versions};
use crate::evaluate::active_spec;
use crate::tests::edit::{doc, state_with, tree_data};
use crate::{BuildError, BuildState};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn node(id: u32, kind: &str, edges: &[u32]) -> Value {
    json!({
        "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
        "id": id, "name": format!("Node {id}"), "kind": kind, "ascendancy_name": null,
        "out_edges": edges, "in_edges": [], "stats": [], "grant_passive_points": 0
    })
}

/// `PoE` 1 tree: class start 1 - 2 - mastery 8. The tree `3_29` also has node 7 after node 2.
fn poe1_tree(version: &str) -> Value {
    let mut nodes = vec![
        node(1, "class_start", &[2]),
        node(2, "normal", &[8]),
        node(8, "mastery", &[]),
    ];
    if version == "3_29" {
        nodes.push(node(7, "normal", &[]));
    }
    json!({
        "game": "poe1", "tree_version": version, "upstream_commit": "t", "groups": [],
        "mastery_effects": {},
        "classes": [{"id": 1, "name": "Marauder", "base_str": 20, "base_dex": 10,
                     "base_int": 10, "start_node": 1, "ascendancies": []}],
        "nodes": nodes
    })
}

/// Specs: two of the old tree `3_29`, one of the target tree `3_30`. Node 65600 is a cluster node.
const POE1_XML: &str = r#"<PathOfBuilding><Build level="10" className="Marauder"/>
<Tree activeSpec="2">
  <Spec title="First" classId="1" ascendClassId="0" treeVersion="3_29" nodes="1,2"/>
  <Spec title="Old" classId="1" ascendClassId="0" treeVersion="3_29" nodes="1,2,7,8,65600">
    <Sockets><Socket nodeId="7" itemId="3"/></Sockets>
  </Spec>
  <Spec title="New" classId="1" ascendClassId="0" treeVersion="3_30" nodes="1,2"/>
</Tree></PathOfBuilding>"#;

fn poe1_state() -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut game_data = tree_data(poe1_tree("3_30"))?;
    game_data.trees.insert(
        "3_29".to_owned(),
        serde_json::from_value(poe1_tree("3_29"))?,
    );
    let mut state = state_with(POE1_XML)?;
    state.load_game_data(game_data);
    Ok(state)
}

fn specs(state: &BuildState) -> Result<&[TreeSpec], BuildError> {
    Ok(&doc(state)?.specs)
}

fn summary(spec: &TreeSpec) -> (Option<&str>, Option<&str>, &[u32]) {
    (
        spec.title.as_deref(),
        spec.tree_version.as_deref(),
        &spec.nodes,
    )
}

#[test]
fn versions_list_the_loaded_trees_and_the_version_of_the_active_spec() -> TestResult {
    let state = poe1_state()?;
    let game_data = state.game_data(Game::Poe1).ok_or("no game data")?;
    let option = |version: &str, label: &str| TreeVersionOption {
        version: version.to_owned(),
        label: label.to_owned(),
    };
    assert_eq!(
        tree_versions(doc(&state)?, game_data),
        TreeVersions {
            options: vec![option("3_29", "3.29"), option("3_30", "3.30")],
            active: "3_29".to_owned(),
            target: "3_30".to_owned(),
            convert_target: "3_30".to_owned(),
        }
    );
    Ok(())
}

#[test]
fn convert_replaces_the_active_spec_and_drops_the_nodes_of_the_old_tree() -> TestResult {
    let mut state = poe1_state()?;
    state.convert_tree_spec("3_30", false)?;
    let specs = specs(&state)?;
    assert_eq!(specs.len(), 3);
    // Node 7 is not in the tree 3_30, and mastery 8 has no effect. The cluster node stays.
    assert_eq!(
        summary(&specs[1]),
        (Some("Old"), Some("3_30"), &[1, 2, 65600][..])
    );
    assert_eq!(
        specs[1].sockets.get(&7),
        Some(&3),
        "jewels stay as upstream"
    );
    assert_eq!(doc(&state)?.active_spec, 2);
    assert_eq!(specs[0].tree_version.as_deref(), Some("3_29"));
    Ok(())
}

#[test]
fn copy_and_convert_keeps_the_old_spec_and_activates_the_new_one() -> TestResult {
    let mut state = poe1_state()?;
    state.convert_tree_spec("3.30", true)?;
    let specs = specs(&state)?;
    assert_eq!(specs.len(), 4);
    assert_eq!(
        summary(&specs[1]),
        (Some("Old"), Some("3_29"), &[1, 2, 7, 8, 65600][..])
    );
    assert_eq!(
        summary(&specs[2]),
        (Some("Old"), Some("3_30"), &[1, 2, 65600][..])
    );
    assert_eq!(doc(&state)?.active_spec, 3);
    state.undo()?;
    assert_eq!(self::specs(&state)?.len(), 3, "one undo step");
    Ok(())
}

#[test]
fn convert_all_converts_each_spec_of_another_version() -> TestResult {
    let mut state = poe1_state()?;
    state.convert_all_tree_specs("3_30")?;
    let specs = specs(&state)?;
    let versions: Vec<_> = specs.iter().map(|s| s.tree_version.as_deref()).collect();
    assert_eq!(versions, [Some("3_30"); 3]);
    assert_eq!(specs[1].nodes, [1, 2, 65600]);
    assert_eq!(doc(&state)?.active_spec, 2);
    Ok(())
}

/// Specs of the ruthless and alternate trees, and the trees `3_29`, `3_29_ruthless`,
/// `3_29_alternate`, `3_30`, and `3_30_ruthless`. There is no `3_30_alternate`, as upstream.
fn variant_state() -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut game_data = tree_data(poe1_tree("3_30"))?;
    for version in ["3_29", "3_29_ruthless", "3_29_alternate", "3_30_ruthless"] {
        game_data.trees.insert(
            version.to_owned(),
            serde_json::from_value(poe1_tree(version))?,
        );
    }
    let mut state = state_with(
        r#"<PathOfBuilding><Build level="10" className="Marauder"/><Tree activeSpec="1">
  <Spec title="Ruthless" classId="1" ascendClassId="0" treeVersion="3_29_ruthless" nodes="1,2"/>
  <Spec title="New ruthless" classId="1" ascendClassId="0" treeVersion="3_30_ruthless" nodes="1,2"/>
  <Spec title="Alternate" classId="1" ascendClassId="0" treeVersion="3_29_alternate" nodes="1,2"/>
  <Spec title="Old" classId="1" ascendClassId="0" treeVersion="3_29" nodes="1,2"/>
</Tree></PathOfBuilding>"#,
    )?;
    state.load_game_data(game_data);
    Ok(state)
}

fn versions(state: &BuildState) -> Result<Vec<Option<&str>>, BuildError> {
    Ok(specs(state)?
        .iter()
        .map(|spec| spec.tree_version.as_deref())
        .collect())
}

/// Upstream `TreeTab:ConvertToVersion` without `ignoreTreeSubType`: the convert bar and
/// "Convert all" keep the variant of a spec when the target tree has it.
#[test]
fn the_convert_bar_and_convert_all_keep_the_variant_of_a_spec() -> TestResult {
    let mut state = variant_state()?;
    let game_data = state.game_data(Game::Poe1).ok_or("no game data")?;
    let versions_of_build = tree_versions(doc(&state)?, game_data);
    assert_eq!(versions_of_build.target, "3_30");
    assert_eq!(versions_of_build.convert_target, "3_30_ruthless");

    let before = specs(&state)?[1].clone();
    state.convert_all_tree_specs("3_30")?;
    assert_eq!(
        versions(&state)?,
        [
            Some("3_30_ruthless"),
            Some("3_30_ruthless"),
            Some("3_30"),
            Some("3_30")
        ]
    );
    assert_eq!(specs(&state)?[1], before, "a spec of the variant stays");
    Ok(())
}

/// Upstream `TreeTab:OpenVersionConvertPopup` with `ignoreTreeSubType`: the drop-down converts to
/// the version that it shows.
#[test]
fn the_version_drop_down_converts_to_the_chosen_version() -> TestResult {
    let mut state = variant_state()?;
    state.convert_tree_spec("3_30", false)?;
    assert_eq!(versions(&state)?[0], Some("3_30"));
    let game_data = state.game_data(Game::Poe1).ok_or("no game data")?;
    let versions_of_build = tree_versions(doc(&state)?, game_data);
    assert_eq!(versions_of_build.convert_target, "3_30");
    Ok(())
}

#[test]
fn convert_to_a_tree_that_is_not_loaded_changes_nothing() -> TestResult {
    let mut state = poe1_state()?;
    let before = doc(&state)?.clone();
    for version in ["3_25", ""] {
        assert!(matches!(
            state.convert_tree_spec(version, false),
            Err(BuildError::UnknownTreeVersion { .. })
        ));
        assert!(matches!(
            state.convert_all_tree_specs(version),
            Err(BuildError::UnknownTreeVersion { .. })
        ));
    }
    assert_eq!(doc(&state)?, &before);
    assert!(!state.can_undo());
    Ok(())
}

#[test]
fn convert_needs_game_data() -> TestResult {
    let mut state = state_with(POE1_XML)?;
    assert!(matches!(
        state.convert_tree_spec("3_30", false),
        Err(BuildError::GameDataNotLoaded(Game::Poe1))
    ));
    Ok(())
}

fn poe2_node(id: u32, edges: &[u32]) -> Value {
    let kind = if id == 1 { "class_start" } else { "normal" };
    node(id, kind, edges)
}

/// `PoE` 2 tree with the Sorceress (class 7). Tree `0_5`: start 1 - 2 - 3 - 4. Tree `1_0`: start
/// 1 - 2, node 3 without a link, and the ascendancies in another order.
fn poe2_tree(version: &str) -> Value {
    let stormweaver =
        json!({"id": "Stormweaver", "name": "Stormweaver", "internal_id": "Sorceress1"});
    let chronomancer =
        json!({"id": "Chronomancer", "name": "Chronomancer", "internal_id": "Sorceress2"});
    let (ascendancies, nodes) = if version == "0_5" {
        (
            json!([stormweaver, chronomancer]),
            json!([
                poe2_node(1, &[2]),
                poe2_node(2, &[3]),
                poe2_node(3, &[4]),
                poe2_node(4, &[])
            ]),
        )
    } else {
        (
            json!([chronomancer, stormweaver]),
            json!([poe2_node(1, &[2]), poe2_node(2, &[]), poe2_node(3, &[])]),
        )
    };
    json!({
        "game": "poe2", "tree_version": version, "upstream_commit": "t", "groups": [],
        "mastery_effects": {}, "attribute_options": pob_fixtures::poe2_attribute_options(),
        "classes": [{"id": 7, "name": "Sorceress", "base_str": 7, "base_dex": 7, "base_int": 15,
                     "start_node": 1, "ascendancies": ascendancies}],
        "nodes": nodes
    })
}

#[test]
fn poe2_convert_finds_the_ascendancy_by_internal_id_and_drops_unlinked_nodes() -> TestResult {
    let mut game_data = crate::tests::game_data(Game::Poe2)?;
    game_data.tree = serde_json::from_value(poe2_tree("1_0"))?;
    game_data.trees.clear();
    game_data
        .trees
        .insert("1_0".to_owned(), game_data.tree.clone());
    game_data
        .trees
        .insert("0_5".to_owned(), serde_json::from_value(poe2_tree("0_5"))?);
    let mut state = BuildState::new();
    state.load_game_data(game_data);
    state.import_build(
        "<PathOfBuilding2><Build level=\"20\" className=\"Sorceress\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"0_5\" classId=\"7\" classInternalId=\"7\" \
         ascendClassId=\"1\" ascendancyInternalId=\"Sorceress1\" nodes=\"1,2,3,4\"/>\
         </Tree></PathOfBuilding2>",
    )?;
    state.convert_tree_spec("1_0", false)?;
    let spec = active_spec(doc(&state)?).ok_or("no spec")?;
    assert_eq!(summary(spec), (None, Some("1_0"), &[1, 2][..]));
    assert_eq!(spec.ascend_class_id, Some(2));
    assert_eq!(spec.ascendancy_internal_id.as_deref(), Some("Sorceress1"));
    assert_eq!(
        doc(&state)?.meta.ascend_class_name.as_deref(),
        Some("Stormweaver")
    );
    Ok(())
}
