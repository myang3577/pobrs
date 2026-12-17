//! The search of the Calcs tab: case-insensitive Lua patterns (`CalcsTab:SearchMatch`).
//!
//! The matcher follows `lstrlib.c` on bytes. The text and the pattern are both lowercased, so
//! `%u` matches lowercase letters as `%l` does.

/// Whether `text` matches the search `query` (`txt:lower():find(searchStr)`). An empty query
/// matches nothing. A malformed pattern, as the user types it, falls back to a plain substring
/// search.
#[must_use]
pub fn lua_pattern_match(text: &str, query: &str) -> bool {
    let pattern = query.to_lowercase();
    if pattern.is_empty() {
        return false;
    }
    let text = text.to_lowercase();
    find(text.as_bytes(), pattern.as_bytes()).unwrap_or_else(|_| text.contains(&pattern))
}

/// Whether a label shows as a search match: never inside a popped-out overlay or for an empty
/// search.
#[must_use]
pub fn label_matches_search(label: &str, search: &str, in_overlay: bool) -> bool {
    !in_overlay && lua_pattern_match(label, search)
}

/// A pattern that Lua rejects, or one too complex to match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PatternError;

const ESCAPE: u8 = b'%';
const MAX_DEPTH: u32 = 200;

/// What remains after one pattern item.
enum Step {
    /// The match ends: at the text index, or with no match.
    Done(Option<usize>),
    /// Matching goes on at a text index and a pattern index.
    Next(usize, usize),
}

impl Step {
    /// Goes on at text index `next` and pattern index `p`, or ends without a match.
    fn advance(next: Option<usize>, p: usize) -> Self {
        next.map_or(Self::Done(None), |next| Self::Next(next, p))
    }
}

#[derive(Clone, Copy)]
enum CaptureLength {
    Unfinished,
    Position,
    Closed(usize),
}

struct Matcher<'a> {
    src: &'a [u8],
    pat: &'a [u8],
    depth: u32,
    captures: Vec<(usize, CaptureLength)>,
}

fn find(src: &[u8], pat: &[u8]) -> Result<bool, PatternError> {
    let anchored = pat.first() == Some(&b'^');
    let start = usize::from(anchored);
    let mut matcher = Matcher {
        src,
        pat,
        depth: MAX_DEPTH,
        captures: Vec::new(),
    };
    for offset in 0..=src.len() {
        matcher.captures.clear();
        if matcher.do_match(offset, start)?.is_some() {
            return matcher.check_closed().map(|()| true);
        }
        if anchored {
            break;
        }
    }
    Ok(false)
}

fn match_class(byte: u8, class: u8) -> bool {
    let matched = match class.to_ascii_lowercase() {
        b'a' => byte.is_ascii_alphabetic(),
        b'c' => byte.is_ascii_control(),
        b'd' => byte.is_ascii_digit(),
        b'g' => byte.is_ascii_graphic(),
        b'l' | b'u' => byte.is_ascii_lowercase(),
        b'p' => byte.is_ascii_punctuation(),
        b's' => byte.is_ascii_whitespace() || byte == 0x0b,
        b'w' => byte.is_ascii_alphanumeric(),
        b'x' => byte.is_ascii_hexdigit(),
        _ => return class == byte,
    };
    if class.is_ascii_uppercase() {
        !matched
    } else {
        matched
    }
}

impl Matcher<'_> {
    fn pat_at(&self, index: usize) -> Option<u8> {
        self.pat.get(index).copied()
    }

    fn check_closed(&self) -> Result<(), PatternError> {
        if self
            .captures
            .iter()
            .any(|(_, length)| matches!(length, CaptureLength::Unfinished))
        {
            Err(PatternError)
        } else {
            Ok(())
        }
    }

    /// End of the single-character class at `p`.
    fn class_end(&self, p: usize) -> Result<usize, PatternError> {
        let first = self.pat_at(p).ok_or(PatternError)?;
        let mut q = p + 1;
        if first == ESCAPE {
            return if q < self.pat.len() {
                Ok(q + 1)
            } else {
                Err(PatternError)
            };
        }
        if first != b'[' {
            return Ok(q);
        }
        if self.pat_at(q) == Some(b'^') {
            q += 1;
        }
        loop {
            let byte = self.pat_at(q).ok_or(PatternError)?;
            q += 1;
            if byte == ESCAPE && q < self.pat.len() {
                q += 1;
            }
            match self.pat_at(q) {
                Some(b']') => return Ok(q + 1),
                Some(_) => {}
                None => return Err(PatternError),
            }
        }
    }

    /// Whether `byte` is in the set `[...]` from `p` (at `[`) to `end` (at `]`).
    fn match_bracket(&self, byte: u8, mut p: usize, end: usize) -> bool {
        let mut positive = true;
        if self.pat_at(p + 1) == Some(b'^') {
            positive = false;
            p += 1;
        }
        p += 1;
        while p < end {
            let current = self.pat[p];
            if current == ESCAPE {
                p += 1;
                if self.pat_at(p).is_some_and(|class| match_class(byte, class)) {
                    return positive;
                }
            } else if self.pat_at(p + 1) == Some(b'-') && p + 2 < end {
                if (current..=self.pat[p + 2]).contains(&byte) {
                    return positive;
                }
                p += 2;
            } else if current == byte {
                return positive;
            }
            p += 1;
        }
        !positive
    }

    fn single_match(&self, s: usize, p: usize, ep: usize) -> bool {
        let Some(&byte) = self.src.get(s) else {
            return false;
        };
        match self.pat[p] {
            b'.' => true,
            ESCAPE => self
                .pat_at(p + 1)
                .is_some_and(|class| match_class(byte, class)),
            b'[' => self.match_bracket(byte, p, ep - 1),
            literal => literal == byte,
        }
    }

    fn do_match(&mut self, s: usize, p: usize) -> Result<Option<usize>, PatternError> {
        if self.depth == 0 {
            return Err(PatternError);
        }
        self.depth -= 1;
        let mut position = (s, p);
        let result = loop {
            match self.step(position.0, position.1) {
                Ok(Step::Next(s, p)) => position = (s, p),
                Ok(Step::Done(end)) => break Ok(end),
                Err(error) => break Err(error),
            }
        };
        self.depth += 1;
        result
    }

    /// Matches the pattern item at `p` against the text at `s`.
    fn step(&mut self, s: usize, p: usize) -> Result<Step, PatternError> {
        let Some(current) = self.pat_at(p) else {
            return Ok(Step::Done(Some(s)));
        };
        match (current, self.pat_at(p + 1)) {
            (b'(', Some(b')')) => self
                .start_capture(s, p + 2, CaptureLength::Position)
                .map(Step::Done),
            (b'(', _) => self
                .start_capture(s, p + 1, CaptureLength::Unfinished)
                .map(Step::Done),
            (b')', _) => self.end_capture(s, p + 1).map(Step::Done),
            (b'$', None) => Ok(Step::Done((s == self.src.len()).then_some(s))),
            (ESCAPE, Some(b'b')) => Ok(Step::advance(self.match_balance(s, p + 2)?, p + 4)),
            (ESCAPE, Some(b'f')) => self.frontier(s, p + 2),
            (ESCAPE, Some(digit)) if digit.is_ascii_digit() => {
                Ok(Step::advance(self.match_capture(s, digit)?, p + 2))
            }
            _ => self.single_step(s, p),
        }
    }

    /// `%f[set]`: the text at `s` enters the set.
    fn frontier(&self, s: usize, p: usize) -> Result<Step, PatternError> {
        if self.pat_at(p) != Some(b'[') {
            return Err(PatternError);
        }
        let ep = self.class_end(p)?;
        let previous = s.checked_sub(1).map_or(0, |index| self.src[index]);
        let next = self.src.get(s).copied().unwrap_or(0);
        let enters =
            !self.match_bracket(previous, p, ep - 1) && self.match_bracket(next, p, ep - 1);
        Ok(if enters {
            Step::Next(s, ep)
        } else {
            Step::Done(None)
        })
    }

    /// A single-character class at `p` with its optional quantifier.
    fn single_step(&mut self, s: usize, p: usize) -> Result<Step, PatternError> {
        let ep = self.class_end(p)?;
        let matched = self.single_match(s, p, ep);
        match self.pat_at(ep) {
            Some(b'?') => {
                if matched && let Some(end) = self.do_match(s + 1, ep + 1)? {
                    return Ok(Step::Done(Some(end)));
                }
                Ok(Step::Next(s, ep + 1))
            }
            Some(b'+') if matched => self.max_expand(s + 1, p, ep).map(Step::Done),
            Some(b'+') => Ok(Step::Done(None)),
            Some(b'*') => self.max_expand(s, p, ep).map(Step::Done),
            Some(b'-') => self.min_expand(s, p, ep).map(Step::Done),
            _ if matched => Ok(Step::Next(s + 1, ep)),
            _ => Ok(Step::Done(None)),
        }
    }

    fn max_expand(&mut self, s: usize, p: usize, ep: usize) -> Result<Option<usize>, PatternError> {
        let mut count = 0;
        while self.single_match(s + count, p, ep) {
            count += 1;
        }
        loop {
            if let Some(end) = self.do_match(s + count, ep + 1)? {
                return Ok(Some(end));
            }
            if count == 0 {
                return Ok(None);
            }
            count -= 1;
        }
    }

    fn min_expand(
        &mut self,
        mut s: usize,
        p: usize,
        ep: usize,
    ) -> Result<Option<usize>, PatternError> {
        loop {
            if let Some(end) = self.do_match(s, ep + 1)? {
                return Ok(Some(end));
            }
            if !self.single_match(s, p, ep) {
                return Ok(None);
            }
            s += 1;
        }
    }

    fn start_capture(
        &mut self,
        s: usize,
        p: usize,
        length: CaptureLength,
    ) -> Result<Option<usize>, PatternError> {
        self.captures.push((s, length));
        let result = self.do_match(s, p)?;
        if result.is_none() {
            self.captures.pop();
        }
        Ok(result)
    }

    fn end_capture(&mut self, s: usize, p: usize) -> Result<Option<usize>, PatternError> {
        let open = self
            .captures
            .iter()
            .rposition(|(_, length)| matches!(length, CaptureLength::Unfinished))
            .ok_or(PatternError)?;
        let start = self.captures[open].0;
        self.captures[open].1 = CaptureLength::Closed(s - start);
        let result = self.do_match(s, p)?;
        if result.is_none() {
            self.captures[open].1 = CaptureLength::Unfinished;
        }
        Ok(result)
    }

    /// `%bxy`: a balanced run from `x` to `y`, with `x` and `y` at `p` and `p + 1`.
    fn match_balance(&self, s: usize, p: usize) -> Result<Option<usize>, PatternError> {
        let (Some(open), Some(close)) = (self.pat_at(p), self.pat_at(p + 1)) else {
            return Err(PatternError);
        };
        if self.src.get(s) != Some(&open) {
            return Ok(None);
        }
        let mut depth = 1_usize;
        for (index, &byte) in self.src.iter().enumerate().skip(s + 1) {
            if byte == close {
                depth -= 1;
                if depth == 0 {
                    return Ok(Some(index + 1));
                }
            } else if byte == open {
                depth += 1;
            }
        }
        Ok(None)
    }

    /// `%1` to `%9`: the text of a closed capture again.
    fn match_capture(&self, s: usize, digit: u8) -> Result<Option<usize>, PatternError> {
        let index = usize::from(digit - b'0')
            .checked_sub(1)
            .ok_or(PatternError)?;
        let &(start, length) = self.captures.get(index).ok_or(PatternError)?;
        let CaptureLength::Closed(length) = length else {
            return Err(PatternError);
        };
        let captured = &self.src[start..start + length];
        Ok(self
            .src
            .get(s..s + length)
            .is_some_and(|text| text == captured)
            .then_some(s + length))
    }
}

#[cfg(test)]
mod tests {
    use super::{label_matches_search, lua_pattern_match};

    #[test]
    fn matches_case_insensitively_with_lua_classes_and_quantifiers() {
        let cases = [
            ("Skill Hit Damage", "hit.*damage", true),
            ("Total DPS", "^total", true),
            ("Total DPS", "dps$", true),
            ("Stage 3 Bonus", "%d+", true),
            ("Armour", "%d+", false),
            ("Cold Resist", "%a+%s+resist", true),
            ("Fire-Res", "fire%-res", true),
            ("abc123", "a.-3", true),
            ("Total DPS", "^dps", false),
        ];
        for (text, query, expected) in cases {
            assert_eq!(lua_pattern_match(text, query), expected, "{text} ~ {query}");
        }
    }

    #[test]
    fn handles_sets_negated_sets_captures_and_malformed_patterns() {
        let cases = [
            ("Cold", "[cf]old", true),
            ("Gold", "[cf]old", false),
            ("Cold", "[^f]old", true),
            ("Fire (10%)", "%(10%%%)", true),
            ("Armour", "[unclosed", false),
            ("a[unclosed", "[unclosed", true),
            ("Armour", "", false),
            ("Armour", "(arm)our", true),
            ("Armour", "(arm", false),
            ("Mana Mana", "(mana) %1", true),
            ("Life (Base)", "%b()", true),
            ("ES", "%", false),
        ];
        for (text, query, expected) in cases {
            assert_eq!(lua_pattern_match(text, query), expected, "{text} ~ {query}");
        }
    }

    #[test]
    fn overlays_and_empty_searches_show_no_match() {
        assert!(label_matches_search("Endurance", "endurance", false));
        assert!(!label_matches_search("Endurance", "endurance", true));
        assert!(!label_matches_search("Endurance", "", false));
    }
}
