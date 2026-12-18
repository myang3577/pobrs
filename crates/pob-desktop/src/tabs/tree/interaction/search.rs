//! Passive tree search state and match stepping backed by `pob-tree-model::search`.

use pob_tree_model::path::locked::locked_nodes;
use pob_tree_model::search::{MatchStep, SearchContext, SearchQuery, step_match};

use crate::tabs::tree::model::BuildTree;

/// Tooltip explaining the passive tree search syntax.
pub(crate) const SEARCH_HELP: &str = "Words must all match; commas separate alternatives. \
\"quoted phrases\" match exact text, -word or !word excludes, /regex/ matches a pattern, \
name:, stat:, oil:, and emotion: limit the field, and is:notable, is:keystone, is:mastery, \
is:socket, is:small, is:cluster, is:allocated, or is:unallocated filter the node. \
Enter selects the next match and Shift+Enter the previous one.";

/// Active search query, matching node IDs, and selected match cursor.
#[derive(Debug, Default)]
pub(crate) struct SearchState {
    query: String,
    matches: Vec<u32>,
    current: Option<u32>,
}

impl SearchState {
    /// Current query text.
    #[must_use]
    pub(crate) fn query(&self) -> &str {
        &self.query
    }

    /// Matching node IDs in graph order.
    #[must_use]
    pub(crate) fn matches(&self) -> &[u32] {
        &self.matches
    }

    /// Currently stepped match node ID, if any.
    #[must_use]
    pub(crate) const fn current(&self) -> Option<u32> {
        self.current
    }

    /// Sets the query text, resets the cursor, and recomputes matches against `build`.
    pub(crate) fn set_query(&mut self, query: String, build: Option<&BuildTree>) {
        self.query = query;
        self.current = None;
        self.recompute(build);
    }

    /// Clears the query and current match.
    pub(crate) fn clear(&mut self) -> bool {
        if self.query.is_empty() && self.matches.is_empty() && self.current.is_none() {
            return false;
        }
        self.query.clear();
        self.matches.clear();
        self.current = None;
        true
    }

    /// Recomputes matches against `build` (for example after allocation or timeless changes).
    pub(crate) fn recompute(&mut self, build: Option<&BuildTree>) {
        let Some(build) = build else {
            self.matches.clear();
            self.current = None;
            return;
        };
        let parsed = SearchQuery::parse(&self.query);
        if parsed.is_empty() {
            self.matches.clear();
            self.current = None;
            return;
        }
        let locked = locked_nodes(&build.graph, &build.marks.allocated, false);
        let ctx = SearchContext {
            allocated: &build.marks.allocated,
            timeless: &build.marks.annotations.timeless,
            cluster_sockets: &build.marks.cluster_sockets,
            locked: &locked,
        };
        self.matches = parsed.matching_nodes(&build.graph, &ctx);
        if let Some(current) = self.current
            && !self.matches.contains(&current)
        {
            self.current = None;
        }
    }

    /// Steps to the next or previous match and returns the selected node ID.
    pub(crate) fn step(&mut self, direction: MatchStep) -> Option<u32> {
        let next = step_match(&self.matches, self.current, direction);
        self.current = next;
        next
    }
}
