//! Scan of a line for the earliest and longest match of a table (`scan` in `ModParser.lua`).

mod pattern;

/// The texts that a Lua pattern captured.
#[derive(Debug, Clone, Default)]
pub(super) struct Captures(Vec<String>);

impl Captures {
    /// The text of capture `index`, counted from 1. A missing capture is empty.
    pub(super) fn text(&self, index: usize) -> &str {
        self.0.get(index - 1).map_or("", String::as_str)
    }

    /// The number of capture `index`. A capture that is not a number is 0.
    pub(super) fn num(&self, index: usize) -> f64 {
        self.text(index).parse().unwrap_or(0.0)
    }
}

/// How the keys of a table match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Keys {
    /// Lua patterns.
    Patterns,
    /// Lua patterns that must match the whole line.
    WholeLine,
    /// Plain text.
    Plain,
}

/// Bits of a [`Trigrams`] set.
const TRIGRAM_BITS: usize = 4096;

/// The three-byte sequences of a line. It rejects most keys of a table without a match attempt.
struct Trigrams([u64; TRIGRAM_BITS / 64]);

impl Trigrams {
    fn of(line: &str) -> Self {
        let mut set = [0; TRIGRAM_BITS / 64];
        for window in line.as_bytes().windows(3) {
            let hash = trigram_hash(window);
            set[hash / 64] |= 1 << (hash % 64);
        }
        Self(set)
    }

    fn contains_all(&self, hashes: &[usize]) -> bool {
        hashes
            .iter()
            .all(|hash| self.0[hash / 64] & (1 << (hash % 64)) != 0)
    }
}

fn trigram_hash(window: &[u8]) -> usize {
    window
        .iter()
        .fold(0, |hash: usize, byte| hash * 31 + usize::from(*byte))
        % TRIGRAM_BITS
}

struct Key<T> {
    /// Text that every match contains, as hashes of its three-byte sequences.
    required: Vec<usize>,
    text: String,
    value: T,
}

/// A table of keys and values that a line is scanned for.
pub(super) struct Table<T> {
    keys: Keys,
    entries: Vec<Key<T>>,
}

impl<T: Copy> Table<T> {
    pub(super) fn new(keys: Keys, parts: &[&[(&str, T)]]) -> Self {
        let entries = parts
            .iter()
            .flat_map(|part| part.iter())
            .map(|&(key, value)| Key {
                required: required_text(key, keys),
                text: match keys {
                    Keys::WholeLine => format!("^{key}$"),
                    Keys::Patterns | Keys::Plain => key.to_owned(),
                },
                value,
            })
            .collect();
        Self { keys, entries }
    }

    /// Removes the earliest and longest match from `line` and returns its value and captures.
    pub(super) fn take(&self, line: &mut String) -> Option<(T, Captures)> {
        let (value, found, _) = self.best(line)?;
        line.replace_range(found.start..found.end, "");
        Some((value, Captures(found.captures)))
    }

    /// Finds the earliest and longest match without mutating `line`, returning
    /// `(value, start, end, key_len, captures)` for merging with another table.
    pub(super) fn best_match(&self, line: &str) -> Option<(T, usize, usize, usize, Captures)> {
        let (value, found, key_len) = self.best(line)?;
        Some((
            value,
            found.start,
            found.end,
            key_len,
            Captures(found.captures),
        ))
    }

    /// The value and captures of a key that matches the whole line.
    pub(super) fn whole_line(&self, line: &str) -> Option<(T, Captures)> {
        let (value, found, _) = self.best(line)?;
        (found.start == 0 && found.end == line.len()).then_some((value, Captures(found.captures)))
    }

    fn best(&self, line: &str) -> Option<(T, pattern::Match, usize)> {
        let trigrams = Trigrams::of(line);
        let mut best: Option<(T, pattern::Match, usize)> = None;
        for key in &self.entries {
            if !trigrams.contains_all(&key.required) {
                continue;
            }
            let Some(found) = self.find(line, &key.text) else {
                continue;
            };
            let better = best.as_ref().is_none_or(|(_, old, old_len)| {
                (found.start, old.end, *old_len) < (old.start, found.end, key.text.len())
            });
            if better {
                best = Some((key.value, found, key.text.len()));
            }
        }
        best
    }

    fn find(&self, line: &str, key: &str) -> Option<pattern::Match> {
        if self.keys != Keys::Plain {
            return pattern::find(line, key);
        }
        let start = line.find(key)?;
        Some(pattern::Match {
            start,
            end: start + key.len(),
            captures: Vec::new(),
        })
    }
}

/// Hashes of the three-byte sequences that every match of `key` contains.
fn required_text(key: &str, keys: Keys) -> Vec<usize> {
    let mut hashes = Vec::new();
    for run in literal_runs(key, keys) {
        hashes.extend(run.windows(3).map(trigram_hash));
    }
    hashes
}

/// The longest literal texts of `key`: the characters between its classes and optional items.
fn literal_runs(key: &str, keys: Keys) -> Vec<Vec<u8>> {
    let bytes = key.as_bytes();
    if keys == Keys::Plain {
        return vec![bytes.to_vec()];
    }
    let mut runs = vec![Vec::new()];
    let mut index = 0;
    while let Some(&byte) = bytes.get(index) {
        let next = bytes.get(index + 1).copied();
        let (literal, len) = match byte {
            b'(' | b')' | b'^' | b'$' => {
                index += 1;
                continue;
            }
            b'.' => (None, 1),
            b'%' => (next.filter(u8::is_ascii_punctuation), 2),
            b'[' => (None, set_len(&bytes[index..])),
            _ => (Some(byte), 1),
        };
        index += len;
        let quantifier = bytes.get(index).filter(|b| b"?*+-".contains(b));
        index += usize::from(quantifier.is_some());
        let required = literal.filter(|_| quantifier.is_none_or(|q| *q == b'+'));
        if let (Some(literal), Some(run)) = (required, runs.last_mut()) {
            run.push(literal);
        }
        if required.is_none() || quantifier.is_some() {
            runs.push(Vec::new());
        }
    }
    runs
}

fn set_len(set: &[u8]) -> usize {
    let mut len = 1 + usize::from(set.get(1) == Some(&b'^'));
    loop {
        len += if set.get(len) == Some(&b'%') { 2 } else { 1 };
        if set.get(len).is_none_or(|byte| *byte == b']') {
            return len + 1;
        }
    }
}

/// Collapses runs of whitespace and trims the line.
pub(super) fn squash(line: &str) -> String {
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}
