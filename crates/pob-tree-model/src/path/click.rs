//! What a click on a node allocates or removes.

use super::finder::PathFinder;
use super::trace::trace_ends_at;
use crate::overlay::WeaponSet;

/// A path of this length or more allocates as a path. A shorter one toggles the node.
pub(super) const MIN_MULTI_NODE_PATH: usize = 2;

/// The change of the build that a click on a node makes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeClick {
    /// Allocates the node next to the allocated nodes, or removes the allocated node.
    Toggle(u32),
    /// Allocates the nodes of the path, from the allocated side to the clicked node.
    AllocatePath(Vec<u32>),
}

impl PathFinder<'_> {
    /// The allocation mode of a Ctrl+Shift click on node `id` in weapon set `set`. An
    /// ascendancy node is always in the main tree, as upstream `clickAllocMode`
    /// (`PassiveTreeView.lua`).
    #[must_use]
    pub fn weapon_set_click_mode(&self, id: u32, set: WeaponSet) -> Option<WeaponSet> {
        let ascendancy = self
            .graph()
            .node(id)
            .is_some_and(|node| node.ascendancy_name.is_some());
        (!ascendancy).then_some(set)
    }

    /// The change of a click on node `id` in allocation mode `mode`. A click on the end of the
    /// Shift `trace` allocates the trace, as upstream `PassiveTreeView.lua` does. Other clicks
    /// follow the shortest path. `None` when no path reaches the node, or when a rule of the
    /// global nodes blocks the click. A Ctrl+Shift click takes `mode` from
    /// [`Self::weapon_set_click_mode`].
    #[must_use]
    pub fn click(
        &self,
        id: u32,
        mode: Option<WeaponSet>,
        trace: Option<&[u32]>,
    ) -> Option<NodeClick> {
        if let Some(trace) = trace.filter(|trace| trace_ends_at(Some(trace), id)) {
            return self
                .global_block(id, mode)
                .is_none()
                .then(|| NodeClick::AllocatePath(trace.to_vec()));
        }
        let path = self.path_in(id, mode)?;
        if self.global_block(id, mode).is_some() {
            return None;
        }
        if path.len() >= MIN_MULTI_NODE_PATH {
            Some(NodeClick::AllocatePath(path))
        } else {
            Some(NodeClick::Toggle(id))
        }
    }
}
