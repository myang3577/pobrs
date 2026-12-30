//! The text and pattern tests of one search word against one line.

use std::ops::ControlFlow;

use fancy_regex::{Regex, RegexBuilder};

use super::fuzzy;

/// The longest pattern. A longer one matches as text, which keeps the compile of a query fast.
const MAX_PATTERN_LENGTH: usize = 128;

/// The most backtracking steps of one line test. A test that needs more does not match, so a
/// pattern that backtracks without end cannot stop the search.
const BACKTRACK_LIMIT: usize = 100_000;

/// The test of one search word against one line, without regard to case.
#[derive(Debug, Clone)]
pub struct LineTest(Test);

#[derive(Debug, Clone)]
enum Test {
    /// The line contains the text, which is in lower case.
    Text(String),
    /// As [`Test::Text`], but the user typed the text as a plain word, so a close line can also
    /// match.
    Word(String),
    /// The pattern matches the line.
    Pattern(Regex),
}

impl LineTest {
    /// The test that the line contains `text`, without regard to case.
    pub(crate) fn text(text: &str) -> Self {
        Self(Test::Text(text.to_lowercase()))
    }

    /// The test of a plain word: the line contains `word`, without regard to case, or is close to
    /// it ([`LineTest::distance`]).
    pub(crate) fn word(word: &str) -> Self {
        Self(Test::Word(word.to_lowercase()))
    }

    /// The test of a `/pattern/flags` word. The pattern can look around and refer back to a
    /// group. A pattern that is too long, that repeats a group which already repeats, or that
    /// does not compile matches as text. The search always ignores case. The flags `m` and `s`
    /// apply; `g`, `i`, and `u` change nothing.
    pub(crate) fn pattern(pattern: &str, flags: &str) -> Self {
        if pattern.encode_utf16().count() > MAX_PATTERN_LENGTH || has_nested_quantifier(pattern) {
            return Self::text(pattern);
        }
        let has_flag = |flag: char| flags.chars().any(|c| c.eq_ignore_ascii_case(&flag));
        RegexBuilder::new(pattern)
            .case_insensitive(true)
            .multi_line(has_flag('m'))
            .dot_matches_new_line(has_flag('s'))
            .backtrack_limit(BACKTRACK_LIMIT)
            .build()
            .map_or_else(|_| Self::text(pattern), |regex| Self(Test::Pattern(regex)))
    }

    /// Whether `line` passes the test.
    #[must_use]
    pub fn matches(&self, line: &str) -> bool {
        match &self.0 {
            Test::Text(text) | Test::Word(text) => contains_ignoring_case(line, text),
            Test::Pattern(regex) => regex.is_match(line).unwrap_or(false),
        }
    }

    /// Whether `line` equals the test text as a whole string (without regard to case). Regex
    /// patterns do not match exact-only fields such as passive node IDs outside dev mode.
    #[must_use]
    pub fn matches_exact(&self, line: &str) -> bool {
        match &self.0 {
            Test::Text(text) | Test::Word(text) => line.eq_ignore_ascii_case(text),
            Test::Pattern(_) => false,
        }
    }

    /// How far `line` is from the test: 0 when it passes, and more for a plain word with skipped
    /// letters or typing errors. `None` when the line is not close.
    #[must_use]
    pub fn distance(&self, line: &str) -> Option<u32> {
        if self.matches(line) {
            return Some(0);
        }
        match &self.0 {
            Test::Word(word) => fuzzy::distance(line, word),
            Test::Text(_) | Test::Pattern(_) => None,
        }
    }
}

/// Whether `line` contains `lower`, which is in lower case, without regard to case. An ASCII
/// text needs no copy of the line.
fn contains_ignoring_case(line: &str, lower: &str) -> bool {
    if !lower.is_ascii() {
        return line.to_lowercase().contains(lower);
    }
    let needle = lower.as_bytes();
    needle.is_empty()
        || line
            .as_bytes()
            .windows(needle.len())
            .any(|window| window.eq_ignore_ascii_case(needle))
}

/// Whether `c` ends a line. An escape does not take it.
fn is_line_terminator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// The length in bytes of the escape at the start of `rest`, a backslash and one character.
pub(crate) fn escape_len(rest: &str) -> Option<usize> {
    let mut chars = rest.chars();
    if chars.next() != Some('\\') {
        return None;
    }
    chars
        .next()
        .filter(|&c| !is_line_terminator(c))
        .map(|c| 1 + c.len_utf8())
}

/// The length of the character class `[...]` at the start of `rest`.
fn class_len(rest: &str) -> Option<usize> {
    let mut at = 1;
    loop {
        let tail = rest.get(at..)?;
        match tail.chars().next()? {
            ']' => return Some(at + 1),
            '\\' => at += escape_len(tail)?,
            c => at += c.len_utf8(),
        }
    }
}

/// Whether a `{n}`, `{n,}`, or `{n,m}` quantifier repeats more than once.
fn is_repeating_braces(inner: &str) -> bool {
    // A number too large for u64 repeats.
    let many = |digits: &str| digits.parse::<u64>().map_or(true, |count| count > 1);
    match inner.split_once(',') {
        None => many(inner),
        Some((_, "")) => true,
        Some((_, max)) => many(max),
    }
}

/// The length of the `{n}`, `{n,}`, or `{n,m}` quantifier at the start of `rest`, and whether it
/// repeats more than once.
fn braces_len(rest: &str) -> Option<(usize, bool)> {
    let body = rest.strip_prefix('{')?;
    let end = body.find('}')?;
    let inner = body.get(..end)?;
    let (min, max) = inner.split_once(',').unwrap_or((inner, ""));
    let digits = |text: &str| text.bytes().all(|b| b.is_ascii_digit());
    (!min.is_empty() && digits(min) && digits(max)).then(|| (end + 2, is_repeating_braces(inner)))
}

/// The length of the quantifier at the start of `rest`, and whether it repeats more than once.
fn quantifier_len(rest: &str) -> Option<(usize, bool)> {
    match rest.chars().next()? {
        '+' | '*' => Some((1, true)),
        '?' => Some((1, false)),
        '{' => braces_len(rest),
        _ => None,
    }
}

/// Marks the innermost open group as one that holds a quantifier.
fn mark_quantified(groups: &mut [bool]) {
    if let Some(last) = groups.last_mut() {
        *last = true;
    }
}

/// Closes the innermost open group at the `)` that starts `rest`, and returns the length of the
/// `)` and its quantifier. Breaks when the group holds a quantifier and repeats.
fn close_group(groups: &mut Vec<bool>, rest: &str) -> ControlFlow<(), usize> {
    let after = rest.get(1..).and_then(quantifier_len);
    let inner = groups.pop().unwrap_or(false);
    if inner && after.is_some_and(|(_, repeats)| repeats) {
        return ControlFlow::Break(());
    }
    if inner || after.is_some() {
        mark_quantified(groups);
    }
    ControlFlow::Continue(1 + after.map_or(0, |(len, _)| len))
}

/// Whether `pattern` repeats a group that already holds a quantifier, such as `(a+)+`. Such a
/// pattern is a common mistake that matches far more than the user wants.
fn has_nested_quantifier(pattern: &str) -> bool {
    let mut groups: Vec<bool> = Vec::new();
    let mut at = 0;
    while let Some(rest) = pattern.get(at..) {
        let Some(c) = rest.chars().next() else {
            break;
        };
        let step = match c {
            '\\' => escape_len(rest),
            '[' => class_len(rest),
            '(' => {
                groups.push(false);
                Some(if rest.get(1..2) == Some("?") { 2 } else { 1 })
            }
            ')' => match close_group(&mut groups, rest) {
                ControlFlow::Break(()) => return true,
                ControlFlow::Continue(len) => Some(len),
            },
            '+' | '*' | '?' | '{' => quantifier_len(rest).map(|(len, _)| {
                mark_quantified(&mut groups);
                len
            }),
            _ => None,
        };
        at += step.unwrap_or(c.len_utf8());
    }
    false
}

#[cfg(test)]
mod tests {
    use super::has_nested_quantifier;

    #[test]
    fn finds_repeated_groups_that_already_repeat() {
        for pattern in [
            "([a-z ]+)+$",
            "(a+)+",
            "(a*)+",
            "(a+){2,}",
            "((a+))+",
            "(a{2})*",
        ] {
            assert!(has_nested_quantifier(pattern), "{pattern}");
        }
        for pattern in [
            "(?:fire)+",
            "(fire){2}",
            "(a+)?",
            "(a+){1}",
            "(a+){0,1}",
            r"\(a+\)+",
            "[(a+)]+",
            "a{x}",
            "(a+",
        ] {
            assert!(!has_nested_quantifier(pattern), "{pattern}");
        }
    }
}
