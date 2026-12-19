//! The path that the user traces while Shift is down, as upstream `PassiveTreeView.lua` does.

use pob_core::Game;

use crate::layout::{NodeStyle, TreeGraph};

/// Whether Shift starts a trace. `PoE` 2 uses Ctrl+Shift-click for weapon sets instead.
#[must_use]
pub fn is_tracing(game: Game, shift: bool, ctrl: bool) -> bool {
    shift && (game == Game::Poe1 || !ctrl)
}

/// Whether the trace ends at node `id`. `trace` is `None` when the user does not trace.
#[must_use]
pub fn trace_ends_at(trace: Option<&[u32]>, id: u32) -> bool {
    trace.and_then(<[u32]>::last) == Some(&id)
}

/// Whether node `id` accepts a click: once a trace has started, only its last node does.
#[must_use]
pub fn accepts_trace_click(trace: Option<&[u32]>, id: u32) -> bool {
    trace.and_then(<[u32]>::last).is_none_or(|&last| last == id)
}

/// A Shift trace. The first hover starts it with the path to the node. Later, a node next to
/// the last traced node joins the end of the trace, and the trace rejects other nodes. A traced
/// mastery ends the trace. A click on the last traced node allocates the whole trace.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Trace {
    /// The nodes from the allocated tree to the last traced node. Empty before the first hover.
    pub nodes: Vec<u32>,
    /// The hovered node.
    pub hover: Option<u32>,
    /// Whether the hovered node is not part of the trace, so it shows no tooltip or path.
    pub rejected: bool,
}

impl Trace {
    /// Moves the pointer to `hover`. `path_to` gives the shortest path from the allocated nodes
    /// to a node, or `None` when no path reaches it.
    pub fn step(
        &mut self,
        hover: Option<u32>,
        graph: &TreeGraph,
        path_to: impl FnOnce(u32) -> Option<Vec<u32>>,
    ) {
        self.hover = hover;
        let Some(id) = hover else {
            self.rejected = false;
            return;
        };
        self.rejected = !self.extend(id, graph, path_to);
    }

    /// Adds node `id` to the trace. False when the node does not extend the trace.
    fn extend(
        &mut self,
        id: u32,
        graph: &TreeGraph,
        path_to: impl FnOnce(u32) -> Option<Vec<u32>>,
    ) -> bool {
        let Some(path) = path_to(id) else {
            return false;
        };
        let Some(&last) = self.nodes.last() else {
            self.nodes = path;
            return true;
        };
        if last == id {
            return true;
        }
        let traced = self.nodes.contains(&id);
        let last_is_mastery = graph
            .node(last)
            .is_some_and(|node| node.kind == NodeStyle::Mastery);
        if !graph.neighbors(id).any(|next| next == last) || (!traced && last_is_mastery) {
            return false;
        }
        self.nodes.retain(|&step| step != id);
        self.nodes.push(id);
        true
    }
}
