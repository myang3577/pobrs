//! Finds the aliases of keywords in text.

use rustc_hash::FxHashMap;

/// A trie of lowercase aliases. Each alias leads to the index of its keyword.
#[derive(Debug, Clone, Default)]
pub(super) struct AliasMatcher {
    /// The child node of each `(node, char)` edge. Node 0 is the root.
    edges: FxHashMap<(usize, char), usize>,
    /// The keyword index of the alias that ends at each node.
    ends: Vec<Option<usize>>,
}

/// A match of an alias: the byte range in the text and the keyword index of the alias.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct AliasMatch {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) keyword: usize,
}

impl AliasMatcher {
    /// A matcher of `aliases`, each an alias and the keyword index it leads to.
    pub(super) fn new<'a>(aliases: impl IntoIterator<Item = (&'a str, usize)>) -> Self {
        let mut edges = FxHashMap::default();
        let mut ends = vec![None];
        for (alias, keyword) in aliases {
            let mut node = 0;
            for c in alias.chars().flat_map(fold) {
                node = *edges.entry((node, c)).or_insert_with(|| {
                    ends.push(None);
                    ends.len() - 1
                });
            }
            if node != 0 {
                ends[node] = Some(keyword);
            }
        }
        Self { edges, ends }
    }

    /// The leftmost, longest, and non-overlapping matches of aliases in `text`. The match ignores
    /// case, and a match cannot start or end inside a word.
    pub(super) fn find(&self, text: &str) -> Vec<AliasMatch> {
        let mut matches = Vec::new();
        let mut pos = 0;
        let mut prev: Option<char> = None;
        while let Some(first) = text[pos..].chars().next() {
            let inside_word = is_word(first) && prev.is_some_and(is_word);
            if let Some(found) = (!inside_word).then(|| self.longest_at(text, pos)).flatten() {
                prev = text[..found.end].chars().next_back();
                pos = found.end;
                matches.push(found);
            } else {
                prev = Some(first);
                pos += first.len_utf8();
            }
        }
        matches
    }

    /// The longest match that starts at byte `start` of `text` and ends at a word boundary.
    fn longest_at(&self, text: &str, start: usize) -> Option<AliasMatch> {
        let mut node = 0;
        let mut longest = None;
        let mut rest = text[start..].char_indices().peekable();
        'chars: while let Some((at, c)) = rest.next() {
            for folded in fold(c) {
                match self.edges.get(&(node, folded)) {
                    Some(&next) => node = next,
                    None => break 'chars,
                }
            }
            let Some(keyword) = self.ends[node] else {
                continue;
            };
            let inside_word = is_word(c) && rest.peek().is_some_and(|&(_, next)| is_word(next));
            if !inside_word {
                longest = Some(AliasMatch {
                    start,
                    end: start + at + c.len_utf8(),
                    keyword,
                });
            }
        }
        longest
    }
}

/// The chars that `c` matches in an alias: its lowercase form, and a space for any whitespace.
fn fold(c: char) -> impl Iterator<Item = char> {
    let c = if c.is_whitespace() { ' ' } else { c };
    c.to_lowercase()
}

/// Whether `c` is part of a word. A match must not start or end between two such chars.
fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}
