//! Where the notables of a cluster jewel sit on its ring (`Modules/ItemTools.lua`,
//! `itemLib.getClusterJewelNotablePositions`).

use super::data::notable_sort_order;
use super::{parse_cluster_spec, place};
use crate::item::ParsedItem;
use crate::mod_parser::ModParser;

/// The place of a cluster notable, relative to the entrance of the cluster.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotablePlace {
    /// Near the entrance.
    Front,
    /// Far from the entrance.
    Back,
    /// The end of a small cluster.
    End,
}

/// A notable of a cluster jewel and its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterNotablePosition {
    /// Name of the notable.
    pub name: String,
    /// Where the notable sits.
    pub place: NotablePlace,
}

/// The notables of cluster jewel `item` in ring order, with their places. Empty for a keystone
/// cluster and for a notable that has no cluster sort order.
#[must_use]
pub fn cluster_notable_positions(
    item: &ParsedItem,
    parser: &ModParser,
) -> Vec<ClusterNotablePosition> {
    let Some(spec) = parse_cluster_spec(item, parser) else {
        return Vec::new();
    };
    let unknown = spec
        .notables
        .iter()
        .any(|name| notable_sort_order(&name.to_ascii_lowercase()) == u16::MAX);
    if spec.keystone.is_some() || unknown {
        return Vec::new();
    }
    let layout = spec.layout;
    let placed = place(&spec, 0);
    placed
        .notables
        .into_iter()
        .zip(placed.notable_indices)
        .map(|(name, index)| {
            let place = if layout.size_index == 0 {
                NotablePlace::End
            } else if index * 4 > layout.total_indices && index * 4 < layout.total_indices * 3 {
                NotablePlace::Back
            } else {
                NotablePlace::Front
            };
            ClusterNotablePosition { name, place }
        })
        .collect()
}
