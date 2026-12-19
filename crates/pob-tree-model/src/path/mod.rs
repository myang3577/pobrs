//! Paths through the tree: which nodes a click allocates, Shift traces, locked nodes, and the
//! nodes that a weapon set cannot take.

mod click;
mod finder;
mod global;
pub mod locked;
mod preview;
#[cfg(test)]
mod tests;
mod trace;
mod unconnected;

pub use self::click::NodeClick;
pub use self::finder::PathFinder;
pub use self::global::GlobalNodeBlock;
pub use self::preview::{
    PreviewRequest, count_unallocated_nodes, needs_alone_preview, preview_request,
};
pub use self::trace::{Trace, accepts_trace_click, is_tracing, trace_ends_at};
pub use self::unconnected::UnconnectedNodes;
