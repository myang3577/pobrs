//! Indexes over the static parser tables, so a line is only tested against entries that can match.

use std::iter::successors;

use super::{Phrase, Scanned, cut, leading_literal};

#[derive(Default)]
struct Node {
    /// `(byte, node)`, sorted by byte.
    children: Vec<(u8, usize)>,
    /// Positions of the keys that end here, in table order.
    ids: Vec<usize>,
}

/// Byte trie over literal keys.
struct Trie {
    nodes: Vec<Node>,
}

impl Trie {
    fn new(keys: impl Iterator<Item = &'static str>) -> Self {
        let mut trie = Self {
            nodes: vec![Node::default()],
        };
        for (id, key) in keys.enumerate() {
            let node = key
                .bytes()
                .fold(0, |node, byte| trie.child_or_add(node, byte));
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
    fn prefixes(&self, text: &[u8]) -> impl Iterator<Item = (usize, &[usize])> {
        let mut bytes = text.iter();
        successors(Some(0), move |&node| self.child(node, *bytes.next()?))
            .enumerate()
            .filter_map(|(len, node)| {
                let ids = self.nodes[node].ids.as_slice();
                (!ids.is_empty()).then_some((len, ids))
            })
    }
}

/// Literal phrase tables, searched as one table in the given order.
pub(in crate::mod_parser) struct PhraseIndex<T: 'static> {
    trie: Trie,
    entries: Vec<&'static T>,
}

impl<T: Phrase> PhraseIndex<T> {
    pub(in crate::mod_parser) fn new(tables: &[&'static [T]]) -> Self {
        let entries: Vec<&'static T> = tables.iter().copied().flatten().collect();
        Self {
            trie: Trie::new(entries.iter().map(|entry| entry.phrase())),
            entries,
        }
    }

    /// Finds the best match: lowest start, then longest phrase, then earliest table entry.
    pub(in crate::mod_parser) fn scan(&self, line: &str) -> Option<Scanned<'static, T>> {
        line.char_indices()
            .find_map(|(start, _)| self.scan_at(line, start))
    }

    /// Like [`Self::scan`], but only for matches at the start of the line (Lua `^`).
    pub(in crate::mod_parser) fn scan_start(&self, line: &str) -> Option<Scanned<'static, T>> {
        self.scan_at(line, 0)
    }

    fn scan_at(&self, line: &str, start: usize) -> Option<Scanned<'static, T>> {
        let (len, ids) = self.trie.prefixes(&line.as_bytes()[start..]).last()?;
        let end = start + len;
        Some(Scanned {
            entry: self.entries[ids[0]],
            rest: cut(line, start, end),
            start,
            end,
        })
    }
}

/// Template tables keyed by the literal text before the first capture, searched as one table.
pub(in crate::mod_parser) struct TemplateIndex<T: 'static> {
    trie: Trie,
    entries: Vec<&'static (&'static str, T)>,
}

impl<T> TemplateIndex<T> {
    pub(in crate::mod_parser) fn new(tables: &[&'static [(&'static str, T)]]) -> Self {
        let entries: Vec<_> = tables.iter().copied().flatten().collect();
        Self {
            trie: Trie::new(entries.iter().map(|entry| leading_literal(entry.0))),
            entries,
        }
    }

    /// Entries that can match at the start of `line`, in table order.
    pub(in crate::mod_parser) fn at_start(
        &self,
        line: &str,
    ) -> impl Iterator<Item = &'static (&'static str, T)> + '_ {
        let ids = self.trie.prefixes(line.as_bytes());
        self.in_table_order(ids.flat_map(|(_, ids)| ids).copied().collect())
    }

    /// Entries that can match somewhere in `line`, in table order.
    pub(in crate::mod_parser) fn anywhere(
        &self,
        line: &str,
    ) -> impl Iterator<Item = &'static (&'static str, T)> + '_ {
        let bytes = line.as_bytes();
        let ids = (0..bytes.len()).flat_map(|start| self.trie.prefixes(&bytes[start..]));
        self.in_table_order(ids.flat_map(|(_, ids)| ids).copied().collect())
    }

    fn in_table_order(
        &self,
        mut ids: Vec<usize>,
    ) -> impl Iterator<Item = &'static (&'static str, T)> + '_ {
        ids.sort_unstable();
        ids.dedup();
        ids.into_iter().map(|id| self.entries[id])
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Phrase, find_template};
    use super::{PhraseIndex, TemplateIndex};

    type Entry = (&'static str, u8);

    impl Phrase for Entry {
        fn phrase(&self) -> &'static str {
            self.0
        }
    }

    static FIRST: &[Entry] = &[("fire damage", 1), ("damage", 2), ("fire", 3)];
    static SECOND: &[Entry] = &[
        ("increased fire", 4),
        ("fire damage", 5),
        ("damage over", 6),
    ];

    fn matched(line: &str) -> Option<(u8, usize, usize)> {
        let found = PhraseIndex::new(&[FIRST, SECOND]).scan(line)?;
        Some((found.entry.1, found.start, found.end))
    }

    #[test]
    fn lowest_start_beats_a_longer_later_phrase() {
        assert_eq!(matched("increased fire damage"), Some((4, 0, 14)));
        assert_eq!(matched("fire damage over time"), Some((1, 0, 11)));
    }

    #[test]
    fn same_start_takes_longest_then_earliest_entry() {
        assert_eq!(matched("more fire damage"), Some((1, 5, 16)));
        assert_eq!(matched("damage over time"), Some((6, 0, 11)));
        assert_eq!(matched("fire res"), Some((3, 0, 4)));
        assert_eq!(matched("cold res"), None);
        assert_eq!(matched(""), None);
    }

    #[test]
    fn anchored_scan_ignores_later_matches() {
        let index = PhraseIndex::new(&[FIRST]);
        assert!(index.scan_start("more damage").is_none());
        assert_eq!(index.scan_start("damage").map(|s| s.entry.1), Some(2));
    }

    static TEMPLATES: &[Entry] = &[("# life", 1), ("gain #", 2), ("gain # life", 3), ("*", 4)];

    #[test]
    fn templates_keep_table_order_across_wildcards_and_literals() {
        let index = TemplateIndex::new(&[TEMPLATES]);
        let ids = |found: Vec<&Entry>| found.into_iter().map(|e| e.1).collect::<Vec<_>>();
        assert_eq!(ids(index.at_start("gain 5 life").collect()), [1, 2, 3, 4]);
        assert_eq!(ids(index.at_start("you gain 5").collect()), [1, 4]);
        assert_eq!(ids(index.anywhere("you gain 5").collect()), [1, 2, 3, 4]);
    }

    #[test]
    fn unanchored_template_finds_the_first_matching_position() {
        let span = |s, template| find_template(s, template, false).map(|(_, a, b)| (a, b));
        // The second occurrence of the literal overlaps the first one.
        assert_eq!(span("a a a 5", "a a #"), Some((2, 7)));
        assert_eq!(span("x 12 to 3", "# to #"), Some((2, 9)));
        assert_eq!(span("1 +2 life", "$ life"), Some((2, 9)));
        assert_eq!(span("x -2 life", "~ life"), Some((2, 9)));
        assert_eq!(span("+2 life", "# life"), Some((1, 7)));
        assert_eq!(span("é deal fire", "@ fire"), Some((3, 12)));
        assert_eq!(
            find_template("you gain 5", "gain #", true).map(|f| f.2),
            None
        );
    }
}
