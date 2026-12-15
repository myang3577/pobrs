//! Art names that a passive tree node carries for the tree view.

use serde::{Deserialize, Serialize};

/// The frame art of a `PoE 2` node in each state (upstream `nodeOverlay`). A node without it uses
/// the frame of its node type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeOverlay {
    /// Frame of an allocated or hovered node.
    pub alloc: String,
    /// Frame of a node on the previewed path.
    pub path: String,
    /// Frame of any other node.
    pub unalloc: String,
}
