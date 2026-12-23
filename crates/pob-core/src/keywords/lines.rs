//! Finds the keywords of a line of game text from the links that the client has in that line.

use std::borrow::Cow;
use std::ops::Range;

use rustc_hash::FxHashMap;

/// The texts that the game and the item data put before a client line.
const PREFIXES: [&str; 5] = [
    "Bonded: ",
    "Small Passive Skills in Radius also grant ",
    "Notable Passive Skills in Radius also grant ",
    "While a Unique Enemy is in your Presence, ",
    "While a Pinnacle Atlas Boss is in your Presence, ",
];

/// A keyword in a line: the byte range in the text and the index of the keyword.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct LineLink {
    pub(super) range: Range<usize>,
    pub(super) keyword: usize,
}

/// The links of each client line that has one, by the key of the line. The ranges are in the key.
#[derive(Debug, Clone, Default)]
pub(super) struct LinkedLines {
    lines: FxHashMap<String, Vec<LineLink>>,
}

impl LinkedLines {
    /// Adds the client line `text` with its `links`, whose ranges are in `text`.
    pub(super) fn insert(&mut self, text: &str, links: Vec<LineLink>) {
        let line = LineKey::new(text);
        let links = links
            .into_iter()
            .map(|link| LineLink {
                range: line.key_at(link.range.start)..line.key_at(link.range.end),
                keyword: link.keyword,
            })
            .collect();
        self.lines.insert(line.key, links);
    }

    /// The links of the lines of `text`, in order. A line has links only if it is a client line,
    /// with any numbers, or a client line after one of [`PREFIXES`].
    pub(super) fn find(&self, text: &str) -> Vec<LineLink> {
        let mut found = Vec::new();
        let mut start = 0;
        for line in text.split('\n') {
            if !self.find_line(line, start, &mut found)
                && let Some(prefix) = PREFIXES.iter().find(|prefix| line.starts_with(*prefix))
            {
                self.find_line(&line[prefix.len()..], start + prefix.len(), &mut found);
            }
            start += line.len() + 1;
        }
        found
    }

    /// Adds the links of `line`, which starts at byte `start` of the text. Returns whether it is a
    /// client line with links.
    fn find_line(&self, line: &str, start: usize, found: &mut Vec<LineLink>) -> bool {
        let key = LineKey::new(line);
        let Some(links) = self.lines.get(&key.key) else {
            return false;
        };
        found.extend(links.iter().map(|link| LineLink {
            range: start + key.text_at(link.range.start)..start + key.text_at(link.range.end),
            keyword: link.keyword,
        }));
        true
    }
}

/// The key of a line: its text in lowercase, without outer whitespace and the bullet that some
/// client lines start with, and with `#` for each number. A number includes its sign and a
/// `(10-20)` range.
#[derive(Debug)]
pub(super) struct LineKey {
    pub(super) key: String,
    /// The start of the text of the key in the line.
    start: usize,
    /// Each number: the byte of its `#` in the key and its range in the line.
    numbers: Vec<(usize, Range<usize>)>,
}

impl LineKey {
    pub(super) fn new(line: &str) -> Self {
        let text = line.trim_start();
        let text = text.strip_prefix('\u{2022}').unwrap_or(text).trim_start();
        let start = line.len() - text.len();
        let end = start + text.trim_end().len();
        let mut key = String::with_capacity(end - start);
        let mut numbers = Vec::new();
        let mut at = start;
        while let Some(c) = line[at..end].chars().next() {
            if let Some(len) = number_len(&line[at..end]) {
                numbers.push((key.len(), at..at + len));
                key.push('#');
                at += len;
            } else {
                key.push(c.to_ascii_lowercase());
                at += c.len_utf8();
            }
        }
        Self {
            key,
            start,
            numbers,
        }
    }

    /// The byte of the key for byte `at` of the line. A byte inside a number gives its `#`.
    fn key_at(&self, at: usize) -> usize {
        match self.numbers.iter().rfind(|(_, range)| range.start < at) {
            Some((key, range)) if at < range.end => *key,
            Some((key, range)) => key + 1 + (at - range.end),
            None => at - self.start,
        }
    }

    /// The byte of the line for byte `at` of the key.
    fn text_at(&self, at: usize) -> usize {
        match self.numbers.iter().rfind(|(key, _)| *key < at) {
            Some((key, range)) => range.end + (at - key - 1),
            None => self.start + at,
        }
    }
}

/// The length of the number at the start of `text`: `#`, `12`, `1,234.5`, or `(1-2)`, with an
/// optional sign.
fn number_len(text: &str) -> Option<usize> {
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    let sign = text.len() - unsigned.len();
    let len = if unsigned.starts_with('#') {
        1
    } else if let Some(range) = unsigned.strip_prefix('(') {
        range_len(range)? + 1
    } else {
        digits_len(unsigned)?
    };
    Some(sign + len)
}

/// The length of `1-2)` at the start of `text`. Each end can be negative.
fn range_len(text: &str) -> Option<usize> {
    let after_min = &text[signed_len(text)?..];
    let max = after_min.strip_prefix(['-', '\u{2013}'])?;
    let rest = max[signed_len(max)?..].strip_prefix(')')?;
    Some(text.len() - rest.len())
}

fn signed_len(text: &str) -> Option<usize> {
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    Some(text.len() - unsigned.len() + digits_len(unsigned)?)
}

/// The length of the digits at the start of `text`, with separators between them.
fn digits_len(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let is_digit = |at: usize| bytes.get(at).is_some_and(u8::is_ascii_digit);
    if !is_digit(0) {
        return None;
    }
    let mut len = 1;
    while is_digit(len) || (matches!(bytes.get(len), Some(b'.' | b',')) && is_digit(len + 1)) {
        len += 1;
    }
    Some(len)
}

/// `template` with `#` for each placeholder (`{0}`, `{0:+d}`) of a client line.
#[must_use]
pub fn fill_placeholders(template: &str) -> Cow<'_, str> {
    if !template.contains('{') {
        return Cow::Borrowed(template);
    }
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let Some(close) = rest[open..].find('}') else {
            rest = &rest[open..];
            break;
        };
        out.push('#');
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    Cow::Owned(out)
}
