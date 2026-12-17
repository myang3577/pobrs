//! The nodes that differ between the active spec and a compared spec.

use crate::scene::NodeSet;

/// The nodes that differ between the active spec and a compared spec.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpecCompare {
    /// Nodes that only the compared spec allocates.
    pub added: NodeSet,
    /// Nodes that only the active spec allocates.
    pub removed: NodeSet,
    /// Nodes that both specs allocate, in different weapon sets.
    pub moved: NodeSet,
    /// Nodes that both specs allocate, with another mastery effect or another jewel.
    pub changed: NodeSet,
}

impl SpecCompare {
    /// Whether the node differs between the specs.
    #[must_use]
    pub fn touches(&self, id: u32) -> bool {
        self.added.contains(&id) || self.removed.contains(&id)
    }
}
