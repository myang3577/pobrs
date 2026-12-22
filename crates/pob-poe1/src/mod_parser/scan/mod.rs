//! Table scans (`scan` in `ModParser.lua`): the earliest match wins, then the longest match, then
//! the longest key.

mod lua_pattern;
mod trie;

pub(super) use lua_pattern::Captures;
use lua_pattern::{Match, first_bytes, match_at, match_line};
use trie::Trie;

/// A table entry: the text or Lua pattern to find, and what it stands for.
pub(super) type Entry<T> = (&'static str, T);

/// Result of a scan.
pub(super) struct Scanned<'a, T> {
    /// Value of the matched entry.
    pub(super) value: &'a T,
    /// Line without the matched text.
    pub(super) rest: String,
    pub(super) captures: Captures,
}

/// Entries whose key is literal text.
pub(super) struct TextTable<T: 'static> {
    trie: Trie,
    entries: Vec<&'static Entry<T>>,
}

impl<T> TextTable<T> {
    pub(super) fn new(tables: &[&'static [Entry<T>]]) -> Self {
        let entries: Vec<_> = tables.iter().copied().flatten().collect();
        Self {
            trie: Trie::new(entries.iter().map(|entry| entry.0.into()).enumerate()),
            entries,
        }
    }

    pub(super) fn scan(&self, line: &str) -> Option<Scanned<'static, T>> {
        let bytes = line.as_bytes();
        let (start, (len, ids)) = (0..bytes.len()).find_map(|start| {
            let longest = self.trie.prefixes(&bytes[start..]).last()?;
            Some((start, longest))
        })?;
        Some(Scanned {
            value: &self.entries[ids[0]].1,
            rest: cut(line, start, start + len),
            captures: Captures::default(),
        })
    }
}

fn cut(line: &str, start: usize, end: usize) -> String {
    format!("{}{}", &line[..start], &line[end..])
}

/// Entries whose key is a Lua pattern that can match anywhere, or with `^` only at the start.
pub(super) struct PatternTable<T> {
    entries: Vec<(String, T)>,
    /// Index of the texts that start the matches of each key.
    start: Trie,
    /// The same without the keys that only match at the start of a line.
    anywhere: Trie,
}

impl<T> PatternTable<T> {
    pub(super) fn new(entries: impl Iterator<Item = (String, T)>) -> Self {
        let entries: Vec<_> = entries.collect();
        let index = |anywhere: bool| {
            let all = entries.iter().map(|entry| &entry.0).enumerate();
            let used = all.filter(move |(_, key)| !(anywhere && key.starts_with('^')));
            Trie::new(used.flat_map(|(id, key)| starts(key).into_iter().map(move |s| (id, s))))
        };
        Self {
            start: index(false),
            anywhere: index(true),
            entries,
        }
    }

    pub(super) fn from_tables(tables: &[&[Entry<T>]]) -> Self
    where
        T: Copy,
    {
        let entries = tables.iter().copied().flatten();
        Self::new(entries.map(|&(key, value)| (key.to_owned(), value)))
    }

    pub(super) fn scan(&self, line: &str) -> Option<Scanned<'_, T>> {
        self.scan_with_pos(line).map(|(_, _, _, scanned)| scanned)
    }

    /// Scans `line` and also returns `(start, end, key_len)` for merging with another table.
    pub(super) fn scan_with_pos(
        &self,
        line: &str,
    ) -> Option<(usize, usize, usize, Scanned<'_, T>)> {
        self.scan_at(line, 0, &self.start).or_else(|| {
            let mut starts = line.char_indices().map(|(start, _)| start).skip(1);
            starts.find_map(|start| self.scan_at(line, start, &self.anywhere))
        })
    }

    fn scan_at(
        &self,
        line: &str,
        start: usize,
        trie: &Trie,
    ) -> Option<(usize, usize, usize, Scanned<'_, T>)> {
        let mut best: Option<(usize, Match)> = None;
        let prefixes = trie.prefixes(&line.as_bytes()[start..]);
        for &id in prefixes.flat_map(|(_, ids)| ids) {
            let key = &self.entries[id].0;
            let pattern = key.strip_prefix('^').unwrap_or(key);
            let Some(found) = match_at(pattern, line, start) else {
                continue;
            };
            let rank = |id: usize, m: &Match| (m.end, self.entries[id].0.len());
            if best
                .as_ref()
                .is_none_or(|(old, m)| rank(id, &found) > rank(*old, m))
            {
                best = Some((id, found));
            }
        }
        let (id, found) = best?;
        let end = found.end;
        let key_len = self.entries[id].0.len();
        let scanned = Scanned {
            value: &self.entries[id].1,
            rest: cut(line, start, end),
            captures: found.captures(line),
        };
        Some((start, end, key_len, scanned))
    }
}

/// Texts of which one starts every match of a Lua pattern.
fn starts(pattern: &str) -> Vec<Vec<u8>> {
    let fixed = fixed_start(pattern);
    if !fixed.is_empty() {
        return vec![fixed];
    }
    let pattern = pattern.strip_prefix('^').unwrap_or(pattern);
    first_bytes(pattern).into_iter().map(|b| vec![b]).collect()
}

/// Fixed text at the start of a Lua pattern.
fn fixed_start(pattern: &str) -> Vec<u8> {
    let bytes = pattern.strip_prefix('^').unwrap_or(pattern).as_bytes();
    let mut key = Vec::new();
    let mut at = 0;
    while let Some((byte, next)) = literal(bytes, at) {
        key.push(byte);
        at = next;
    }
    key
}

/// The literal character at `at`, with the position after it. `None` when it has a quantifier.
fn literal(pattern: &[u8], at: usize) -> Option<(u8, usize)> {
    let (byte, next) = match *pattern.get(at)? {
        b'%' => {
            let escaped = *pattern.get(at + 1)?;
            (!escaped.is_ascii_alphanumeric()).then_some((escaped, at + 2))?
        }
        b'(' | b')' | b'.' | b'[' | b']' | b'*' | b'-' | b'?' | b'^' | b'$' => return None,
        // Lua takes a `+` at the start of a pattern as a literal.
        b'+' if at > 0 => return None,
        byte => (byte, at + 1),
    };
    let quantified = matches!(pattern.get(next), Some(b'*' | b'+' | b'-' | b'?'));
    (!quantified).then_some((byte, next))
}

/// Entries whose key is a Lua pattern for a whole line.
pub(super) struct LineTable<T> {
    entries: Vec<(String, T)>,
    /// Index of the start of each key, with every number replaced by [`NUMBER`].
    trie: Trie,
}

/// Stands for any number in a [`LineTable`] key. Lines do not contain this byte.
const NUMBER: u8 = 0;

impl<T> LineTable<T> {
    pub(super) fn new(entries: impl Iterator<Item = (String, T)>) -> Self {
        let entries: Vec<_> = entries.collect();
        Self {
            trie: Trie::new(
                entries
                    .iter()
                    .map(|entry| pattern_key(entry.0.as_bytes()))
                    .enumerate(),
            ),
            entries,
        }
    }

    /// Finds the entry that matches the whole `line`, returning its pattern length as well.
    pub(super) fn find_with_len(&self, line: &str) -> Option<(usize, &T, Captures)> {
        let key = line_key(line.as_bytes());
        let mut best: Option<(usize, Match)> = None;
        for &id in self.trie.prefixes(&key).flat_map(|(_, ids)| ids) {
            let pattern = &self.entries[id].0;
            let longer = best
                .as_ref()
                .is_none_or(|(old, _)| pattern.len() > self.entries[*old].0.len());
            if longer && let Some(found) = match_line(pattern, line) {
                best = Some((id, found));
            }
        }
        let (id, found) = best?;
        Some((
            self.entries[id].0.len(),
            &self.entries[id].1,
            found.captures(line),
        ))
    }

    /// Finds the entry that matches the whole `line`.
    #[cfg(test)]
    pub(super) fn find(&self, line: &str) -> Option<(&T, Captures)> {
        self.find_with_len(line)
            .map(|(_, value, caps)| (value, caps))
    }
}

fn line_key(line: &[u8]) -> Vec<u8> {
    let mut key = Vec::with_capacity(line.len());
    let mut at = 0;
    while let Some(&byte) = line.get(at) {
        let signed = usize::from(matches!(byte, b'+' | b'-'));
        let digits = number_len(&line[at + signed..]);
        if digits == 0 {
            key.push(byte);
            at += 1;
        } else {
            key.push(NUMBER);
            at += signed + digits;
        }
    }
    key
}

/// Length of the number that starts `text`. A dot needs a digit after it.
fn number_len(text: &[u8]) -> usize {
    let digit = |at: usize| text.get(at).is_some_and(u8::is_ascii_digit);
    let mut len = 0;
    while digit(len) || (len > 0 && text.get(len) == Some(&b'.') && digit(len + 1)) {
        len += 1;
    }
    len
}

/// The start of a Lua pattern up to the first part that is neither fixed text nor a number.
fn pattern_key(pattern: &[u8]) -> Vec<u8> {
    let mut key = Vec::new();
    let mut at = 0;
    loop {
        if let Some(next) = number_item(pattern, at) {
            key.push(NUMBER);
            at = next;
        } else if let Some((byte, next)) = literal(pattern, at) {
            key.push(byte);
            at = next;
        } else {
            return key;
        }
    }
}

/// Position after a number at `at`: an optional sign, then digits or a digit class, with or
/// without a capture around them.
fn number_item(pattern: &[u8], at: usize) -> Option<usize> {
    let rest = &pattern[at..];
    let skip = |text: &[u8], words: &[&[u8]]| {
        let word = words.iter().find(|word| text.starts_with(word));
        word.map_or(0, |word| word.len())
    };
    let signs: &[&[u8]] = &[b"[%+%-]?", b"[%+%-]", b"%+?", b"%-?", b"%+", b"%-", b"+"];
    let mut len = skip(rest, signs);
    let open = skip(&rest[len..], &[b"("]);
    len += open;
    len += skip(&rest[len..], signs);
    let classes: &[&[u8]] = &[b"[%d%.]+", b"%d+%.?%d*", b"%d+", b"%d"];
    let digits = match skip(&rest[len..], classes) {
        0 => number_len(&rest[len..]),
        class => class,
    };
    len += digits;
    let next = rest.get(len);
    if digits == 0 || (open > 0 && next != Some(&b')')) {
        return None;
    }
    let quantified = open == 0 && matches!(next, Some(b'*' | b'+' | b'-' | b'?'));
    (!quantified).then_some(at + len + open)
}

#[cfg(test)]
mod tests {
    use super::{LineTable, PatternTable, TextTable, fixed_start, line_key, pattern_key};

    static TEXT: &[(&str, u8)] = &[("fire damage", 1), ("damage", 2), ("fire", 3)];

    #[test]
    fn text_scan_takes_the_earliest_then_the_longest_match() {
        let table = TextTable::new(&[TEXT]);
        let found = |line| table.scan(line).map(|s| (*s.value, s.rest));
        assert_eq!(found("cold damage, fire"), Some((2, "cold , fire".into())));
        assert_eq!(found("more fire damage"), Some((1, "more ".into())));
        assert_eq!(found("cold"), None);
    }

    static PATTERNS: &[(&str, u8)] = &[
        ("^gain ", 1),
        ("(%d+) charges?", 2),
        ("charge", 3),
        ("(%d+) charges", 4),
    ];

    #[test]
    fn pattern_scan_anchors_and_prefers_the_longest_key() {
        let table = PatternTable::from_tables(&[PATTERNS]);
        let found = |line| {
            let scanned = table.scan(line)?;
            Some((*scanned.value, scanned.rest, scanned.captures.num(1)))
        };
        assert_eq!(found("gain 5 charges"), Some((1, "5 charges".into(), 0.0)));
        assert_eq!(found("5 charges"), Some((2, String::new(), 5.0)));
        assert_eq!(found("you gain charge"), Some((3, "you gain ".into(), 0.0)));
    }

    #[test]
    fn keys_hold_the_fixed_start() {
        assert_eq!(fixed_start("^enemies? %(x"), b"enemie");
        assert_eq!(fixed_start("per %+5"), b"per +5");
        assert_eq!(line_key(b"+1.5% to 10-20 x."), b"\0% to \0\0 x.");
        assert_eq!(
            pattern_key(b"%+([%d%.]+)%% to (%d+)%-(%d+) x"),
            b"\0% to \0\0 x"
        );
        assert_eq!(pattern_key(b"([%+%-]?%d+)%%? to"), b"\0");
        assert_eq!(pattern_key(b"at least 40 (%a+)"), b"at least \0 ");
    }

    #[test]
    fn line_table_matches_whole_lines() {
        let entries = [("gain (%d+) life", 1), ("gain (%d+) (%a+)", 2)];
        let table = LineTable::new(entries.iter().map(|&(key, id)| (key.to_owned(), id)));
        let found = |line| {
            table
                .find(line)
                .map(|(id, captures)| (*id, captures.num(1)))
        };
        assert_eq!(found("gain 5 life"), Some((2, 5.0)));
        assert_eq!(found("gain 5 mana"), Some((2, 5.0)));
        assert_eq!(found("gain 5 life now"), None);
    }
}
