//! Lua string patterns, so the tables keep the pattern text of `ModParser.lua`.
//!
//! Supports character classes, sets, the quantifiers `*`, `+`, `-`, and `?`, and captures. The
//! tables use no balanced matches, frontiers, or back references.

/// Text of the captures of a match, in pattern order.
#[derive(Debug, Default, Clone)]
pub(in crate::mod_parser) struct Captures(Vec<String>);

impl Captures {
    /// Capture `index`, counted from 1. Empty when the pattern has no such capture.
    pub(in crate::mod_parser) fn text(&self, index: usize) -> &str {
        index
            .checked_sub(1)
            .and_then(|i| self.0.get(i))
            .map_or("", String::as_str)
    }

    /// Capture `index` as a number (`tonumber`). 0 when it is not a number.
    pub(in crate::mod_parser) fn num(&self, index: usize) -> f64 {
        self.text(index).parse().unwrap_or_default()
    }
}

/// The most captures of a pattern in the tables.
const MAX_CAPTURES: usize = 8;

/// Byte span of a capture. The end is `None` while the capture is open.
#[derive(Debug, Clone, Copy)]
struct Span {
    start: usize,
    end: Option<usize>,
}

/// The captures of a match, and where the match ends.
#[derive(Debug, Clone)]
pub(super) struct Match {
    spans: [Span; MAX_CAPTURES],
    count: usize,
    pub(super) end: usize,
}

impl Match {
    /// Copies the captured text out of the matched line.
    pub(super) fn captures(&self, line: &str) -> Captures {
        let text = |span: &Span| {
            let end = span.end.unwrap_or(span.start);
            String::from_utf8_lossy(&line.as_bytes()[span.start..end]).into_owned()
        };
        Captures(self.spans[..self.count].iter().map(text).collect())
    }
}

/// Matches `pattern`, without a leading `^`, at byte `start` of `line`.
pub(super) fn match_at(pattern: &str, line: &str, start: usize) -> Option<Match> {
    run(pattern, line, start, false)
}

/// Matches `pattern` against the whole `line`.
pub(super) fn match_line(pattern: &str, line: &str) -> Option<Match> {
    run(pattern, line, 0, true)
}

/// Bytes that a match of `pattern` can start with.
pub(super) fn first_bytes(pattern: &str) -> Vec<u8> {
    let starts_with = |byte: &u8| {
        let text = [*byte];
        let matcher = Matcher::new(pattern, &text, false);
        let mut at = 0;
        while let Some(&item) = matcher.pattern.get(at) {
            if matches!(item, b'(' | b')') {
                at += 1;
                continue;
            }
            if matcher.single(at, 0) {
                return true;
            }
            let next = matcher.item_end(at);
            if !matches!(matcher.pattern.get(next), Some(b'?' | b'*' | b'-')) {
                return false;
            }
            at = next + 1;
        }
        false
    };
    (0..=u8::MAX).filter(starts_with).collect()
}

fn run(pattern: &str, line: &str, start: usize, whole: bool) -> Option<Match> {
    let mut matcher = Matcher::new(pattern, line.as_bytes(), whole);
    let end = matcher.step(0, start)?;
    Some(Match {
        spans: matcher.spans,
        count: matcher.count,
        end,
    })
}

struct Matcher<'a> {
    pattern: &'a [u8],
    text: &'a [u8],
    /// The match must end at the end of the text.
    whole: bool,
    spans: [Span; MAX_CAPTURES],
    count: usize,
}

impl<'a> Matcher<'a> {
    const fn new(pattern: &'a str, text: &'a [u8], whole: bool) -> Self {
        Self {
            pattern: pattern.as_bytes(),
            text,
            whole,
            spans: [Span {
                start: 0,
                end: None,
            }; MAX_CAPTURES],
            count: 0,
        }
    }

    /// Matches the pattern from `p` at text position `s`. Returns the end of the match.
    fn step(&mut self, p: usize, s: usize) -> Option<usize> {
        match self.pattern.get(p) {
            None => (!self.whole || s == self.text.len()).then_some(s),
            Some(b'(') => {
                *self.spans.get_mut(self.count)? = Span {
                    start: s,
                    end: None,
                };
                self.count += 1;
                let end = self.step(p + 1, s);
                if end.is_none() {
                    self.count -= 1;
                }
                end
            }
            Some(b')') => {
                let spans = &self.spans[..self.count];
                let open = spans.iter().rposition(|span| span.end.is_none())?;
                self.spans[open].end = Some(s);
                let end = self.step(p + 1, s);
                if end.is_none() {
                    self.spans[open].end = None;
                }
                end
            }
            Some(_) => self.item(p, s),
        }
    }

    /// Matches one character item with its quantifier.
    fn item(&mut self, p: usize, s: usize) -> Option<usize> {
        let next = self.item_end(p);
        match self.pattern.get(next) {
            Some(b'?') => {
                if self.single(p, s)
                    && let Some(end) = self.step(next + 1, s + 1)
                {
                    return Some(end);
                }
                self.step(next + 1, s)
            }
            Some(b'+') => self.greedy(p, next, s, 1),
            Some(b'*') => self.greedy(p, next, s, 0),
            Some(b'-') => self.lazy(p, next, s),
            _ if self.single(p, s) => self.step(next, s + 1),
            _ => None,
        }
    }

    fn greedy(&mut self, p: usize, next: usize, s: usize, least: usize) -> Option<usize> {
        let mut count = 0;
        while self.single(p, s + count) {
            count += 1;
        }
        while count >= least {
            if let Some(end) = self.step(next + 1, s + count) {
                return Some(end);
            }
            count = count.checked_sub(1)?;
        }
        None
    }

    fn lazy(&mut self, p: usize, next: usize, mut s: usize) -> Option<usize> {
        loop {
            if let Some(end) = self.step(next + 1, s) {
                return Some(end);
            }
            if !self.single(p, s) {
                return None;
            }
            s += 1;
        }
    }

    /// Position after the character item at `p`.
    fn item_end(&self, p: usize) -> usize {
        match self.pattern[p] {
            b'%' => p + 2,
            b'[' => {
                let mut at = p + 1;
                if self.pattern.get(at) == Some(&b'^') {
                    at += 1;
                }
                // A `]` directly after the opening bracket is a member of the set.
                loop {
                    at += if self.pattern.get(at) == Some(&b'%') {
                        2
                    } else {
                        1
                    };
                    match self.pattern.get(at) {
                        Some(b']') => return at + 1,
                        None => return self.pattern.len(),
                        Some(_) => {}
                    }
                }
            }
            _ => p + 1,
        }
    }

    /// Returns `true` when the item at `p` matches the byte at `s`.
    fn single(&self, p: usize, s: usize) -> bool {
        let Some(&byte) = self.text.get(s) else {
            return false;
        };
        match self.pattern[p] {
            b'.' => true,
            b'%' => self
                .pattern
                .get(p + 1)
                .is_some_and(|&class| in_class(byte, class)),
            b'[' => in_set(byte, &self.pattern[p + 1..self.item_end(p) - 1]),
            literal => literal == byte,
        }
    }
}

/// Matches `byte` with the class letter after `%`. Any other character is a literal.
const fn in_class(byte: u8, class: u8) -> bool {
    let matched = match class.to_ascii_lowercase() {
        b'a' => byte.is_ascii_alphabetic(),
        b'd' => byte.is_ascii_digit(),
        b'l' => byte.is_ascii_lowercase(),
        b's' => byte.is_ascii_whitespace(),
        b'u' => byte.is_ascii_uppercase(),
        b'w' => byte.is_ascii_alphanumeric(),
        b'p' => byte.is_ascii_punctuation(),
        _ => return class == byte,
    };
    matched != class.is_ascii_uppercase()
}

/// Matches `byte` with the members of a set, without its brackets.
fn in_set(byte: u8, set: &[u8]) -> bool {
    let (negated, mut members) = match set {
        [b'^', rest @ ..] => (true, rest),
        _ => (false, set),
    };
    let mut found = false;
    while let Some((&first, rest)) = members.split_first() {
        (found, members) = match (first, rest) {
            (b'%', [class, rest @ ..]) => (found || in_class(byte, *class), rest),
            (low, [b'-', high, rest @ ..]) => (found || (low..=*high).contains(&byte), rest),
            _ => (found || first == byte, rest),
        };
    }
    found != negated
}

#[cfg(test)]
mod tests {
    use super::{first_bytes, match_at, match_line};

    fn whole(pattern: &str, line: &str) -> Option<Vec<String>> {
        match_line(pattern, line).map(|m| m.captures(line).0)
    }

    #[test]
    fn captures_numbers_and_words() {
        assert_eq!(
            whole(
                "([%+%-]%d+)%%? to (%a+) of (.+)",
                "-10% to level of all gems"
            ),
            Some(vec!["-10".into(), "level".into(), "all gems".into()])
        );
        assert_eq!(
            whole("adds (%d+)%-(%d+) damage", "adds 5-10 damage"),
            Some(vec!["5".into(), "10".into()])
        );
        assert_eq!(whole("gain (%d+) life", "gain 5 lives"), None);
    }

    #[test]
    fn quantifiers_backtrack() {
        assert_eq!(
            whole("r?a?ised? (.-) x", "ised a x x"),
            Some(vec!["a x".into()])
        );
        assert_eq!(
            whole("[hd][ae][va][el] %D+", "have no digits"),
            Some(vec![])
        );
        assert_eq!(whole("%d+%%", "5"), None);
        assert_eq!(match_at("%a+ ", "x one two", 2).map(|m| m.end), Some(6));
    }

    #[test]
    fn sets_negate_and_span_ranges() {
        assert_eq!(whole("[^%d]+", "abc"), Some(vec![]));
        assert_eq!(whole("[a-c%s]+", "a b c"), Some(vec![]));
        assert_eq!(whole("[a-c]+", "abz"), None);
    }

    #[test]
    fn first_bytes_skip_optional_items() {
        assert_eq!(first_bytes("w?h?i[lf]e"), b"hiw");
        assert_eq!(first_bytes("([+%d]%d*)"), b"+0123456789");
    }

    #[test]
    fn a_missing_capture_is_empty() {
        let captures = match_line("(%d+)", "7").map_or_default(|m| m.captures("7"));
        assert!((captures.num(1) - 7.0).abs() < f64::EPSILON);
        assert_eq!(captures.text(2), "");
        assert!(captures.num(0).abs() < f64::EPSILON);
    }
}
