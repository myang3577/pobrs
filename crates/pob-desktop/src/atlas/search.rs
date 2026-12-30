//! The node search of the atlas tree window, in the search syntax of the passive tree.

use gpui::Context;
use pob_format::search::SearchQuery;
use pob_tree_model::layout::TreeGraph;
use pob_tree_model::scene::NodeSet;
use pob_tree_model::search::{MatchStep, SYNTAX, SearchContext, matching_nodes, step_match};
use rustc_hash::FxHashMap;

use super::workspace::AtlasWorkspace;

/// The search text, its matches, and the match that the last step centered.
#[derive(Debug, Default)]
pub(crate) struct AtlasSearch {
    query: String,
    pub(crate) matches: Vec<u32>,
    pub(crate) current: Option<u32>,
}

impl AtlasSearch {
    /// Searches `graph` for `query`; `allocated` answers `is:allocated`.
    pub(crate) fn set_query(&mut self, query: String, graph: &TreeGraph, allocated: &NodeSet) {
        self.query = query;
        self.current = None;
        self.update(graph, allocated);
    }

    /// Searches again after the allocation or the tree changed. The stepped match stays while it
    /// still matches.
    pub(crate) fn update(&mut self, graph: &TreeGraph, allocated: &NodeSet) {
        let parsed = SearchQuery::parse_with(&self.query, &SYNTAX);
        let none = NodeSet::default();
        let context = SearchContext {
            allocated,
            timeless: &FxHashMap::default(),
            cluster_sockets: &none,
            locked: &none,
        };
        self.matches = matching_nodes(&parsed, graph, &context);
        self.current = self.current.filter(|id| self.matches.contains(id));
    }

    /// Steps to the next or previous match and returns it.
    pub(crate) fn step(&mut self, step: MatchStep) -> Option<u32> {
        self.current = step_match(&self.matches, self.current, step);
        self.current
    }

    /// Clears the query and its matches. Returns whether anything cleared.
    pub(crate) fn clear(&mut self) -> bool {
        let had = !self.query.is_empty() || !self.matches.is_empty() || self.current.is_some();
        self.query.clear();
        self.matches.clear();
        self.current = None;
        had
    }
}

impl AtlasWorkspace {
    /// Searches for the passive `node` by its name and shows it in the middle of the view, as soon
    /// as the tree is loaded.
    pub(crate) fn show_passive(&mut self, node: u32, cx: &mut Context<Self>) {
        self.awaited_passive = Some(node);
        self.show_awaited_passive(cx);
    }

    pub(super) fn show_awaited_passive(&mut self, cx: &mut Context<Self>) {
        // The canvas can still have the tree before this one.
        if self.loading.is_some() || self.shown.is_none() {
            return;
        }
        let Some(id) = self.awaited_passive.take() else {
            return;
        };
        // Another version or variant of the tree can be without the passive.
        let name = self
            .open_tree(cx)
            .and_then(|(_, tree)| Some(tree.tree.node(id)?.name.clone()));
        let (Some(canvas), Some(name)) = (self.canvas.clone(), name) else {
            return;
        };
        let query = format!("name:\"{name}\"");
        self.search_input
            .update(cx, |input, cx| input.set_text(query.clone(), cx));
        self.set_search(query, cx);
        self.search.current = Some(id);
        if let Some(snapshot) = self.controller.read(cx).snapshot().cloned() {
            self.update_marks(&snapshot, cx);
        }
        canvas.update(cx, |canvas, cx| canvas.focus_on(id, cx));
    }
}
