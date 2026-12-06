//! `PoE` 1 cluster jewel subgraph validation and adjacency helpers.

use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::tree::PassiveTreeData;
use pob_poe1::calc::{ClusterSubgraphs, cluster_subgraphs};

use super::spec_tree;
use crate::AppError;
use crate::evaluate::CLUSTER_NODE_ID_MIN;
use crate::state::AppState;
use crate::state::edit::not_found;

/// Computes active `PoE` 1 cluster jewel subgraphs; returns `None` for `PoE` 2.
pub(in crate::state) fn cluster_subgraphs_for(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
) -> Option<ClusterSubgraphs> {
    (doc.game == Game::Poe1 && tree.game == Game::Poe1).then(|| cluster_subgraphs(doc, tree))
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
    state: &AppState,
    doc: &BuildDocument,
    node_id: u32,
) -> Result<(), AppError> {
    let Some(tree) = spec_tree(state, doc) else {
        return Ok(());
    };
    if tree.node(node_id).is_some() {
        return Ok(());
    }
    if doc.game == Game::Poe1 && node_id >= CLUSTER_NODE_ID_MIN {
        let subgraphs = cluster_subgraphs(doc, tree);
        if subgraphs.nodes.iter().any(|node| node.id == node_id) {
            return Ok(());
        }
    }
    Err(not_found(format_args!("passive node {node_id}")))
}
