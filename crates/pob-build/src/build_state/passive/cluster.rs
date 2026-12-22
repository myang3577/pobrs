//! `PoE` 1 cluster jewel subgraph validation and adjacency helpers.

use std::collections::BTreeMap;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, ClusterHashFormat, TreeSpec};
use pob_data_gen::tree::PassiveTreeData;
use pob_poe1::calc::{ClusterSubgraphs, legacy_cluster_node_map};

use crate::build_state::edit::not_found;
use crate::evaluate::CLUSTER_NODE_ID_MIN;
use crate::{BuildError, GameData};

/// Computes active `PoE` 1 cluster jewel subgraphs for `doc` and `tree`.
#[must_use]
pub fn cluster_subgraphs(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    game_data: Option<&GameData>,
) -> ClusterSubgraphs {
    if doc.game != Game::Poe1 || tree.game != Game::Poe1 {
        return ClusterSubgraphs::default();
    }
    let fallback = pob_poe1::mod_parser::ModParser::empty();
    let parser = game_data
        .and_then(|gd| gd.poe1_parser().ok())
        .unwrap_or(&fallback);
    pob_poe1::calc::cluster_subgraphs(doc, tree, parser)
}

/// Computes active `PoE` 1 cluster jewel subgraphs; returns `None` for `PoE` 2.
pub(in crate::build_state) fn cluster_subgraphs_for(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    game_data: Option<&GameData>,
) -> Option<ClusterSubgraphs> {
    if doc.game != Game::Poe1 || tree.game != Game::Poe1 {
        return None;
    }
    Some(cluster_subgraphs(doc, tree, game_data))
}

/// Returns neighbors of `node_id` using mounted `PoE` 1 cluster links when available.
pub(super) fn neighbors_with_clusters(
    tree: &PassiveTreeData,
    subgraphs: Option<&ClusterSubgraphs>,
    node_id: u32,
) -> Vec<u32> {
    subgraphs.map_or_else(
        || tree.neighbors(node_id),
        |mounted| mounted.neighbors_for(tree, node_id),
    )
}

/// Validates that `node_id` exists in the active tree or an active `PoE` 1 cluster subgraph.
pub(super) fn validate_node_target(
    tree: Option<&PassiveTreeData>,
    subgraphs: Option<&ClusterSubgraphs>,
    node_id: u32,
) -> Result<(), BuildError> {
    let Some(tree) = tree else {
        return Ok(());
    };
    if tree.node(node_id).is_some() {
        return Ok(());
    }
    if node_id >= CLUSTER_NODE_ID_MIN
        && subgraphs.is_some_and(|mounted| mounted.nodes.iter().any(|node| node.id == node_id))
    {
        return Ok(());
    }
    Err(not_found(format_args!("passive node {node_id}")))
}

/// Converts the cluster jewel node IDs of the spec at `index` from version 1 to the current format
/// (`PassiveSpec:ApplyLegacyClusterNodeRemap`). It changes nothing for a spec in the current
/// format.
pub(crate) fn convert_legacy_cluster_ids(
    doc: &mut BuildDocument,
    index: usize,
    tree: &PassiveTreeData,
    game_data: &GameData,
) {
    let Some(spec) = doc.specs.get(index) else {
        return;
    };
    if spec.cluster_hash_format == ClusterHashFormat::Current {
        return;
    }
    let map = if doc.game == Game::Poe1
        && tree.game == Game::Poe1
        && let Ok(parser) = game_data.poe1_parser()
    {
        legacy_cluster_node_map(doc, spec, tree, parser)
    } else {
        BTreeMap::new()
    };
    if let Some(spec) = doc.specs.get_mut(index) {
        remap_cluster_nodes(spec, &map, tree);
        spec.cluster_hash_format = ClusterHashFormat::Current;
    }
}

/// Moves the allocations and the jewels of `spec` from the version 1 IDs in `map` to the current
/// IDs.
fn remap_cluster_nodes(spec: &mut TreeSpec, map: &BTreeMap<u32, u32>, tree: &PassiveTreeData) {
    let mapped = |id: u32| map.get(&id).copied().unwrap_or(id);
    let (mut nodes, subgraph): (Vec<u32>, Vec<u32>) =
        spec.nodes.iter().partition(|&&id| tree.node(id).is_some());
    let mut subgraph: Vec<u32> = subgraph.into_iter().map(mapped).collect();
    // A version 1 socket can be a node of the tree. Its allocation moves to the current socket.
    for (&legacy, &current) in map {
        if legacy != current && nodes.contains(&legacy) {
            nodes.retain(|&id| id != legacy);
            subgraph.push(current);
        }
    }
    for id in subgraph {
        if !nodes.contains(&id) {
            nodes.push(id);
        }
    }
    spec.nodes = nodes;
    spec.sockets = spec
        .sockets
        .iter()
        .map(|(&node, &item)| (mapped(node), item))
        .collect();
}
