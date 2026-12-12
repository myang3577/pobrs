use pob_core::Game;
use pob_poe1::calc::{ClusterSubgraphs, cluster_subgraphs};
use serde_json::{Value, json};

use super::tests::{TestResult, test_bundle, test_class, test_node};
use crate::evaluate::active_spec;
use crate::{AppError, AppState, GameBundle};

fn grouped_node(
    id: u32,
    name: &str,
    kind: &str,
    orbit: Option<u32>,
    out: &[u32],
    stats: &[&str],
) -> Value {
    let mut node = test_node(id, name, kind, out, stats);
    node["group_id"] = json!(7);
    node["orbit"] = json!(orbit);
    node["orbit_index"] = json!(orbit.map(|_| 0));
    node
}

/// Minimal `PoE` 1 tree with start (1) -> bridge (2) -> large socket (2491), proxy (28650) in
/// group 7, and child expansion socket (10532) whose raw base edge must be ignored.
pub(in crate::state) fn cluster_bundle() -> Result<GameBundle, Box<dyn std::error::Error>> {
    test_bundle(
        Game::Poe1,
        "3_30",
        &[test_class(1, "Marauder", 1, &[])],
        &json!([{"id": 7, "x": 100.0, "y": 200.0, "orbits": [0, 1, 2, 3], "nodes": [28650]}]),
        &[
            grouped_node(1, "Start", "class_start", Some(0), &[2], &[]),
            grouped_node(
                2,
                "Bridge",
                "normal",
                Some(1),
                &[2491],
                &["+10 to Strength"],
            ),
            grouped_node(2491, "Large Socket", "jewel_socket", Some(1), &[10532], &[]),
            grouped_node(10532, "Medium Socket", "jewel_socket", Some(2), &[], &[]),
            grouped_node(28650, "Position Proxy", "normal", None, &[], &[]),
        ],
    )
}

pub(in crate::state) const CLUSTER_XML: &str = "\
<PathOfBuilding><Build level=\"40\" className=\"Marauder\"/>\
<Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" classId=\"1\" nodes=\"1,2,2491\">\
<Sockets><Socket nodeId=\"2491\" itemId=\"1\"/></Sockets></Spec></Tree>\
<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: RARE\n\
Pandemonium Shine\n\
Large Cluster Jewel\n\
Implicits: 0\n\
Adds 8 Passive Skills\n\
2 Added Passive Skills are Jewel Sockets\n\
Added Small Passive Skills grant: +10 to Maximum Life\n\
</Item><ItemSet id=\"1\"/></Items></PathOfBuilding>";

/// Returns the cluster subgraphs of the active build and the cluster node linked to socket 2491.
pub(in crate::state) fn mounted_entrance(
    state: &AppState,
) -> Result<(ClusterSubgraphs, u32), Box<dyn std::error::Error>> {
    let doc = state.active_build().ok_or("missing build")?;
    let tree = state.active_tree()?.ok_or("missing tree")?;
    let subgraphs = cluster_subgraphs(doc, tree);
    let entrance = *subgraphs
        .links
        .get(&2491)
        .and_then(|neighbors| neighbors.iter().find(|&&id| id >= 65_536))
        .ok_or("missing cluster entrance node")?;
    Ok((subgraphs, entrance))
}

/// The cluster node linked to socket 2491 and the next cluster node of the active build.
pub(in crate::state) fn mounted_pair(
    state: &AppState,
) -> Result<(u32, u32), Box<dyn std::error::Error>> {
    let (subgraphs, entrance) = mounted_entrance(state)?;
    let second = *subgraphs
        .links
        .get(&entrance)
        .and_then(|neighbors| neighbors.iter().find(|&&id| id >= 65_536 && id != entrance))
        .ok_or("missing second cluster node")?;
    Ok((entrance, second))
}

#[test]
fn cluster_nodes_can_be_allocated_and_prune_with_outer_socket() -> TestResult {
    let mut state = AppState::new();
    state.load_bundle(cluster_bundle()?);
    state.import_build(CLUSTER_XML)?;

    let (entrance, second) = mounted_pair(&state)?;

    // Unknown high ID is rejected.
    assert!(matches!(
        state.toggle_passive_node(99_999, 0),
        Err(AppError::NotFound(_))
    ));

    // Mounted synthetic cluster nodes can be allocated and previewed.
    let alloc_preview = state.preview_nodes_allocation(&[entrance, second], 0)?;
    assert!(alloc_preview.allocated);
    state.allocate_passive_nodes(&[entrance, second], 0)?;
    let spec = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert!(spec.nodes.contains(&entrance));
    assert!(spec.nodes.contains(&second));

    // Unallocating the outer socket previews and prunes the cluster nodes with it.
    let refund_preview = state.preview_node_toggle(2491, 0)?;
    assert!(!refund_preview.allocated);
    assert!(refund_preview.removed_nodes.contains(&2491));
    assert!(refund_preview.removed_nodes.contains(&entrance));
    assert!(refund_preview.removed_nodes.contains(&second));

    assert!(!state.toggle_passive_node(2491, 0)?);
    let after = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert_eq!(after.nodes, vec![1, 2]);
    Ok(())
}
