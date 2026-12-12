//! Keys of the calculations of one node (`powerCacheKey`). Nodes with the same key change the
//! build in the same way, so they share one calculation.

use std::collections::{HashMap, HashSet};
use std::fmt::Write;

use pob_core::build_xml::TreeSpec;
use pob_core::tree_annotations::PassiveTreeAnnotations;

use super::paths::NodeInfo;

/// What the change of one node depends on besides its own stats.
pub(super) struct KeySource {
    /// Indices of the jewels whose radius holds each node.
    radius: HashMap<u32, Vec<usize>>,
    /// Nodes that a timeless jewel or a tattoo changes. Each has its own key.
    changed: HashSet<u32>,
}

impl KeySource {
    pub(super) fn new(annotations: &PassiveTreeAnnotations, spec: &TreeSpec) -> Self {
        let mut radius: HashMap<u32, Vec<usize>> = HashMap::new();
        for (index, jewel) in annotations.jewel_radii.iter().enumerate() {
            for &node in &jewel.affected_nodes {
                radius.entry(node).or_default().push(index);
            }
        }
        let changed = annotations
            .timeless_nodes
            .iter()
            .map(|node| node.node_id)
            .chain(spec.overrides.iter().map(|over| over.node_id))
            .collect();
        Self { radius, changed }
    }

    /// Key of allocating (or removing) node `id` alone, with the stats of `effect` for a
    /// mastery: its stats, type, and ascendancy, and the jewels whose radius holds it.
    pub(super) fn key(
        &self,
        id: u32,
        info: NodeInfo<'_>,
        effect: Option<&[String]>,
        allocated: bool,
    ) -> String {
        let mut key = format!(
            "{allocated}|{:?}|{}|",
            info.kind,
            info.ascendancy.unwrap_or_default()
        );
        if let Some(effect) = effect {
            // The mastery counts towards its own type (`AllocatedMasteryType`).
            let _ = write!(key, "{}|{}", info.name, effect.join("\n"));
        } else {
            key.push_str(&info.stats.join("\n"));
        }
        for index in self.radius.get(&id).into_iter().flatten() {
            let _ = write!(key, "|r{index}");
        }
        if self.changed.contains(&id) {
            let _ = write!(key, "|#{id}");
        }
        key
    }
}
