//! The search of the passive tree, as upstream `PassiveTreeView.lua` searches the nodes, in the
//! syntax of `pob_format::search`.
//!
//! A word matches the names and the stat lines. The fields `name:`, `stat:`, and `oil:`,
//! `emotion:`, or `distilled:` (recipes) limit a word to one field, and `is:` tests a flag:
//! `allocated`, `unallocated`, `cluster`, `keystone`, `mastery`, `notable`, `small`, or
//! `socket`.

mod subject;
#[cfg(test)]
mod tests;

use pob_core::tree_annotations::TimelessNodeAnnotation;
use pob_format::search::{SearchQuery, SearchSyntax};
use rustc_hash::FxHashMap;

use self::subject::NodeSubject;
use crate::layout::TreeGraph;
use crate::scene::NodeSet;

/// The fields and the flags of the tree search.
pub const SYNTAX: SearchSyntax = SearchSyntax {
    fields: &["name", "stat", "oil", "emotion", "distilled"],
    flags: &[
        "allocated",
        "unallocated",
        "cluster",
        "keystone",
        "mastery",
        "notable",
        "small",
        "socket",
    ],
};

/// The state of the build that some search words read.
#[derive(Debug, Clone, Copy)]
pub struct SearchContext<'a> {
    /// The allocated nodes, for `is:allocated` and `is:unallocated`.
    pub allocated: &'a NodeSet,
    /// The changes of the timeless jewels by node. Their names and stats are searchable.
    pub timeless: &'a FxHashMap<u32, TimelessNodeAnnotation>,
    /// The mounted cluster jewel child sockets, which have tree ids, for `is:cluster`.
    pub cluster_sockets: &'a NodeSet,
    /// The nodes whose unlock constraint is unmet. Upstream does not show them, and its search
    /// skips them (`DoesNodeMatchSearchParams`).
    pub locked: &'a NodeSet,
}

/// The ids of the nodes of `graph` that match `query`, a query of [`SYNTAX`], in graph order.
/// An empty query matches no node.
#[must_use]
pub fn matching_nodes(
    query: &SearchQuery,
    graph: &TreeGraph,
    context: &SearchContext<'_>,
) -> Vec<u32> {
    if query.is_empty() {
        return Vec::new();
    }
    let mut subject = NodeSubject::default();
    graph
        .nodes()
        .iter()
        .filter(|node| !context.locked.contains(&node.id))
        .filter(|node| {
            subject.fill(node, context);
            query.matches(&subject)
        })
        .map(|node| node.id)
        .collect()
}

/// The direction of a step through the search matches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchStep {
    /// The next match.
    Next,
    /// The match before.
    Previous,
}

/// The match one step from `current`, which wraps around at the ends. Without a current match,
/// [`MatchStep::Next`] goes to the first match and [`MatchStep::Previous`] to the last. `None`
/// when there is no match.
#[must_use]
pub fn step_match(matches: &[u32], current: Option<u32>, step: MatchStep) -> Option<u32> {
    let position = current.and_then(|id| matches.iter().position(|&next| next == id));
    let last = matches.len().checked_sub(1)?;
    let index = match (position, step) {
        (None, MatchStep::Next) => 0,
        (None, MatchStep::Previous) => last,
        (Some(at), MatchStep::Next) => {
            if at == last {
                0
            } else {
                at + 1
            }
        }
        (Some(at), MatchStep::Previous) => at.checked_sub(1).unwrap_or(last),
    };
    matches.get(index).copied()
}
