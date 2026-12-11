//! Byte trie over the fixed text at the start of table keys.

use std::iter::successors;

#[derive(Default)]
struct Node {
    /// `(byte, node)`, sorted by byte.
    children: Vec<(u8, usize)>,
    /// Ids of the keys that end here, in table order.
    ids: Vec<usize>,
}

/// Finds the keys that start a text, so a line is only tested against entries that can match.
pub(super) struct Trie {
    nodes: Vec<Node>,
}

impl Trie {
    /// Builds the trie from keys with their ids.
    pub(super) fn new(keys: impl Iterator<Item = (usize, Vec<u8>)>) -> Self {
        let mut trie = Self {
            nodes: vec![Node::default()],
        };
        for (id, key) in keys {
            let node = key
                .iter()
                .fold(0, |node, &byte| trie.child_or_add(node, byte));
            trie.nodes[node].ids.push(id);
        }
        trie
    }

    fn child_or_add(&mut self, node: usize, byte: u8) -> usize {
        let next = self.nodes.len();
        let children = &mut self.nodes[node].children;
        match children.binary_search_by_key(&byte, |child| child.0) {
            Ok(found) => children[found].1,
            Err(slot) => {
                children.insert(slot, (byte, next));
                self.nodes.push(Node::default());
                next
            }
        }
    }

    fn child(&self, node: usize, byte: u8) -> Option<usize> {
        let children = &self.nodes[node].children;
        let found = children.binary_search_by_key(&byte, |child| child.0).ok()?;
        Some(children[found].1)
    }

    /// Yields `(length, ids)` of every key that starts `text`, shortest first.
    pub(super) fn prefixes(&self, text: &[u8]) -> impl Iterator<Item = (usize, &[usize])> {
        let mut bytes = text.iter();
        successors(Some(0), move |&node| self.child(node, *bytes.next()?))
            .enumerate()
            .filter_map(|(len, node)| {
                let ids = self.nodes[node].ids.as_slice();
                (!ids.is_empty()).then_some((len, ids))
            })
    }
}
