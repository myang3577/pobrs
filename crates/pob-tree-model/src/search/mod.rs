//! The search of the passive tree, as upstream `PassiveTreeView.lua` searches the nodes, with
//! more syntax.
//!
//! Commas separate alternatives, and a node matches when it passes every word of one
//! alternative. A word matches the names and the stat lines without regard to case. A word can
//! be a `"quoted phrase"` or a `/pattern/flags` regular expression. A leading `-` or `!` negates
//! a word. The prefixes `name:`, `stat:`, and `oil:`, `emotion:`, or `distilled:` (recipes)
//! limit a word to one field, and `is:` tests a flag: `allocated`, `unallocated`, `cluster`,
//! `keystone`, `mastery`, `notable`, `small`, or `socket`.

mod pattern;
mod query;
mod subject;
#[cfg(test)]
mod tests;

use pob_core::tree_annotations::TimelessNodeAnnotation;
use rustc_hash::FxHashMap;

use self::query::{Term, Token, tokens};
use self::subject::Subject;
use crate::layout::TreeGraph;
use crate::scene::NodeSet;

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

/// A parsed search query.
#[derive(Debug, Clone, Default)]
pub struct SearchQuery {
    alternatives: Vec<Vec<Term>>,
}

impl SearchQuery {
    /// The query of `text`. See the module documentation for the syntax.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let mut alternatives = vec![Vec::new()];
        for token in tokens(text) {
            match token {
                Token::Comma => alternatives.push(Vec::new()),
                Token::Word(word) => {
                    if let (Some(term), Some(terms)) = (Term::parse(word), alternatives.last_mut())
                    {
                        terms.push(term);
                    }
                }
            }
        }
        alternatives.retain(|terms| !terms.is_empty());
        Self { alternatives }
    }

    /// Whether the query has no word, so it matches no node.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.alternatives.is_empty()
    }

    /// The ids of the nodes of `graph` that match, in graph order.
    #[must_use]
    pub fn matching_nodes(&self, graph: &TreeGraph, context: &SearchContext<'_>) -> Vec<u32> {
        if self.is_empty() {
            return Vec::new();
        }
        let mut subject = Subject::default();
        graph
            .nodes()
            .iter()
            .filter(|node| !context.locked.contains(&node.id))
            .filter(|node| {
                subject.fill(node, context);
                self.alternatives
                    .iter()
                    .any(|terms| terms.iter().all(|term| term.matches(&subject)))
            })
            .map(|node| node.id)
            .collect()
    }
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
