//! Jewels in the passive tree sockets of the active spec.

use pob_core::build_xml::BuildDocument;
use pob_data_gen::tree::{NodeKind, PassiveTreeData};

use super::AppState;
use super::edit::{active_spec_mut, not_found};
use crate::AppError;
use crate::evaluate::{CLUSTER_NODE_ID_MIN, active_spec};

/// Checks that `node_id` can hold a jewel in the active spec.
///
/// Cluster jewel sockets are synthetic nodes that the tree data does not list, so they pass when
/// the node is allocated.
fn validate_socket_node(
    doc: &BuildDocument,
    tree: Option<&PassiveTreeData>,
    node_id: u32,
) -> Result<(), AppError> {
    let spec = active_spec(doc).ok_or_else(|| not_found("passive tree spec"))?;
    if !spec.nodes.contains(&node_id) {
        return Err(AppError::InvalidInput(format!(
            "passive node {node_id} is not allocated"
        )));
    }
    let Some(tree) = tree else {
        return Ok(());
    };
    match tree.node(node_id) {
        Some(node) if node.kind == NodeKind::JewelSocket => Ok(()),
        Some(_) => Err(AppError::InvalidInput(format!(
            "node {node_id} is not a jewel socket"
        ))),
        None if node_id >= CLUSTER_NODE_ID_MIN => Ok(()),
        None => Err(not_found(format_args!("passive node {node_id}"))),
    }
}

impl AppState {
    /// Sets or clears the jewel in a passive tree socket of the active spec.
    ///
    /// A jewel that sits in another socket of the spec moves to this socket.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the build has no passive spec, the node is not
    /// allocated or (when game data is loaded) not a jewel socket, or the item does not exist.
    /// The build stays unchanged in that case.
    pub fn set_tree_jewel(&mut self, node_id: u32, item_id: Option<u32>) -> Result<(), AppError> {
        self.recorded(|state| {
            let doc = state.active_build_ref()?;
            validate_socket_node(doc, state.active_tree(), node_id)?;
            if let Some(id) = item_id
                && !doc.items.iter().any(|item| item.id == id)
            {
                return Err(not_found(format_args!("item {id}")));
            }
            let spec = active_spec_mut(state.active_build_mut()?)
                .ok_or_else(|| not_found("passive tree spec"))?;
            match item_id {
                Some(id) => {
                    spec.sockets.retain(|_, socketed| *socketed != id);
                    spec.sockets.insert(node_id, id);
                }
                None => {
                    spec.sockets.remove(&node_id);
                }
            }
            Ok(())
        })
    }
}
