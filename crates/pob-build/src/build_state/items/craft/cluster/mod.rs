//! `PoE` 1 Cluster Jewel enchantment controls and destination socket validation.

#[cfg(test)]
mod enchant_tests;
mod enchants;
mod positions;

use pob_core::build_xml::BuildDocument;
use pob_data_gen::game_data::ClusterJewelDef;
use pob_data_gen::tree::{NodeKind, PassiveTreeData};
use pob_poe1::calc::{cluster_subgraphs, expansion_socket_max_size, is_child_expansion_socket};

pub use self::enchants::{ClusterPatch, ClusterSkillOption, ClusterState};
pub use self::positions::{ClusterNotablePlace, ClusterNotablePosition};
use super::invalid;
use crate::BuildError;
use crate::build_state::jewels::validate_socket_node;

fn cluster_size_index(size: &str) -> Option<u32> {
    match size.trim().to_ascii_lowercase().as_str() {
        "small" => Some(0),
        "medium" => Some(1),
        "large" => Some(2),
        _ => None,
    }
}

fn expansion_size_name(size: u32) -> &'static str {
    match size {
        0 => "Small",
        1 => "Medium",
        2 => "Large",
        _ => "unknown",
    }
}

pub(in crate::build_state::items) fn validate_cluster_destination_socket(
    doc: &BuildDocument,
    tree: Option<&PassiveTreeData>,
    parser: Option<&pob_poe1::mod_parser::ModParser>,
    node_id: u32,
    jewel: &ClusterJewelDef,
) -> Result<(), BuildError> {
    validate_socket_node(doc, tree, node_id)?;
    let Some(max_size) = expansion_socket_max_size(node_id) else {
        return Err(invalid(format!(
            "jewel socket {node_id} is not a cluster jewel expansion socket"
        )));
    };
    let jewel_size = cluster_size_index(&jewel.size)
        .ok_or_else(|| invalid(format!("unknown cluster jewel size '{}'", jewel.size)))?;
    if jewel_size > max_size {
        return Err(invalid(format!(
            "{} does not fit in {} expansion socket {node_id}",
            jewel.base_name,
            expansion_size_name(max_size)
        )));
    }
    if is_child_expansion_socket(node_id)
        && let (Some(tree), Some(parser)) = (tree, parser)
        && !cluster_subgraphs(doc, tree, parser)
            .nodes
            .iter()
            .any(|node| node.id == node_id && node.kind == NodeKind::JewelSocket)
    {
        return Err(invalid(format!(
            "expansion socket {node_id} is not mounted by a parent cluster jewel"
        )));
    }
    Ok(())
}
