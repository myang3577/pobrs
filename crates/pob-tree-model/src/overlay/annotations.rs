//! The item and jewel annotations of the tree by node.

use pob_core::tree_annotations::{PassiveTreeAnnotations, TimelessNodeAnnotation};
use rustc_hash::FxHashMap;

use crate::scene::NodeSet;

/// The annotations of the active tree by node id.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AnnotationIndex {
    /// The nodes that items allocate (anoints in `PoE` 1, instills in `PoE` 2).
    pub anointed: NodeSet,
    /// The nodes that a timeless jewel changes.
    pub timeless: FxHashMap<u32, TimelessNodeAnnotation>,
    /// The nodes in the radius of the jewel in each socket, by socket node id.
    pub radius_nodes: FxHashMap<u32, Vec<u32>>,
    /// The nodes between the Split Personality sockets and the class start.
    pub class_start_nodes: NodeSet,
}

impl AnnotationIndex {
    /// The index of `annotations`.
    #[must_use]
    pub fn new(annotations: &PassiveTreeAnnotations) -> Self {
        Self {
            anointed: annotations
                .anointed_nodes
                .iter()
                .map(|node| node.node_id)
                .collect(),
            timeless: annotations
                .timeless_nodes
                .iter()
                .map(|node| (node.node_id, node.clone()))
                .collect(),
            radius_nodes: annotations
                .jewel_radii
                .iter()
                .map(|jewel| (jewel.socket_id, jewel.affected_nodes.clone()))
                .collect(),
            class_start_nodes: annotations
                .class_start_paths
                .iter()
                .filter(|path| path.scales_jewel)
                .flat_map(|path| path.nodes.iter().copied())
                .collect(),
        }
    }
}
