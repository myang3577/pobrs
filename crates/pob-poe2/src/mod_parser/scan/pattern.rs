//! Matcher for Lua string patterns, so that the parser tables keep the patterns of upstream.

/// The end of a match and the captured texts.
pub(super) struct Match {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) captures: Vec<String>,
}

/// Start and length of a capture. The length is `None` while the capture is open.
type Span = (usize, Option<usize>);

struct Matcher<'a> {
    text: &'a [u8],
    pattern: &'a [u8],
    spans: Vec<Span>,
}

/// Finds the first match of `pattern` in `text` (`string.find`).
pub(super) fn find(text: &str, pattern: &str) -> Option<Match> {
    let pattern = pattern.as_bytes();
    let (pattern, anchored) = match pattern.strip_prefix(b"^") {
        Some(rest) => (rest, true),
        None => (pattern, false),
    };
    let mut matcher = Matcher {
        text: text.as_bytes(),
        pattern,
        spans: Vec::new(),
    };
    let last = if anchored { 0 } else { text.len() };
    (0..=last).find_map(|start| {
        matcher.spans.clear();
        let end = matcher.run(start, 0)?;
        let captures = matcher
            .spans
            .iter()
            .filter_map(|&(from, len)| text.get(from..from + len?))
            .map(str::to_owned)
            .collect();
        Some(Match {
            start,
            end,
            captures,
        })
    })
}

impl Matcher<'_> {
    /// Matches the pattern from `pat` at `pos` and returns the end of the match.
    fn run(&mut self, mut pos: usize, mut pat: usize) -> Option<usize> {
        loop {
            match *self.pattern.get(pat..)? {
                [] => return Some(pos),
                [b'$'] => return (pos == self.text.len()).then_some(pos),
                [b'(', ..] => return self.open_capture(pos, pat + 1),
                [b')', ..] => return self.close_capture(pos, pat + 1),
                _ => {}
            }
            let item_end = self.item_end(pat)?;
            match self.pattern.get(item_end) {
                Some(b'?') => {
                    if self.matches_one(pos, pat, item_end)
                        && let Some(end) = self.run(pos + 1, item_end + 1)
                    {
                        return Some(end);
                    }
                    pat = item_end + 1;
                }
                Some(b'+') => {
                    return self
                        .matches_one(pos, pat, item_end)
                        .then(|| self.expand(pos + 1, pat, item_end))?;
                }
                Some(b'*') => return self.expand(pos, pat, item_end),
                Some(b'-') => return self.expand_lazily(pos, pat, item_end),
                _ => {
                    if !self.matches_one(pos, pat, item_end) {
                        return None;
                    }
                    pos += 1;
                    pat = item_end;
                }
            }
        }
    }

    fn open_capture(&mut self, pos: usize, pat: usize) -> Option<usize> {
        self.spans.push((pos, None));
        let end = self.run(pos, pat);
        if end.is_none() {
            self.spans.pop();
        }
        end
    }

    fn close_capture(&mut self, pos: usize, pat: usize) -> Option<usize> {
        let open = self.spans.iter().rposition(|(_, len)| len.is_none())?;
        let start = self.spans[open].0;
        self.spans[open].1 = Some(pos - start);
        let end = self.run(pos, pat);
        if end.is_none() {
            self.spans[open].1 = None;
        }
        end
    }

    fn expand(&mut self, pos: usize, pat: usize, item_end: usize) -> Option<usize> {
        let mut count = 0;
        while self.matches_one(pos + count, pat, item_end) {
            count += 1;
        }
        (0..=count)
            .rev()
            .find_map(|taken| self.run(pos + taken, item_end + 1))
    }

    fn expand_lazily(&mut self, mut pos: usize, pat: usize, item_end: usize) -> Option<usize> {
        loop {
            if let Some(end) = self.run(pos, item_end + 1) {
                return Some(end);
            }
            if !self.matches_one(pos, pat, item_end) {
                return None;
            }
            pos += 1;
        }
    }

    /// End of the single-character item that starts at `pat`.
    fn item_end(&self, pat: usize) -> Option<usize> {
        match self.pattern.get(pat)? {
            b'%' => Some(pat + 2),
            b'[' => {
                let mut end = pat + 1;
                if self.pattern.get(end) == Some(&b'^') {
                    end += 1;
                }
                loop {
                    let byte = *self.pattern.get(end)?;
                    end += if byte == b'%' { 2 } else { 1 };
                    if self.pattern.get(end) == Some(&b']') {
                        return Some(end + 1);
                    }
                }
            }
            _ => Some(pat + 1),
        }
    }

    fn matches_one(&self, pos: usize, pat: usize, item_end: usize) -> bool {
        let Some(&byte) = self.text.get(pos) else {
            return false;
        };
        match self.pattern.get(pat..item_end) {
            Some([b'.']) => true,
            Some([b'%', class]) => in_class(byte, *class),
            Some([b'[', set @ .., b']']) => in_set(byte, set),
            Some([literal]) => *literal == byte,
            _ => false,
        }
    }
}

fn in_class(byte: u8, class: u8) -> bool {
    let matched = match class.to_ascii_lowercase() {
        b'a' => byte.is_ascii_alphabetic(),
        b'd' => byte.is_ascii_digit(),
        b'l' => byte.is_ascii_lowercase(),
        b's' => byte.is_ascii_whitespace(),
        b'u' => byte.is_ascii_uppercase(),
        b'w' => byte.is_ascii_alphanumeric(),
        _ => return class == byte,
    };
    matched != class.is_ascii_uppercase()
}

fn in_set(byte: u8, set: &[u8]) -> bool {
    let (mut set, negated) = match set {
        [b'^', rest @ ..] => (rest, true),
        _ => (set, false),
    };
    let mut matched = false;
    loop {
        set = match set {
            [] => return matched != negated,
            [b'%', class, rest @ ..] => {
                matched |= in_class(byte, *class);
                rest
            }
            [low, b'-', high, rest @ ..] => {
                matched |= (*low..=*high).contains(&byte);
                rest
            }
            [literal, rest @ ..] => {
                matched |= *literal == byte;
                rest
            }
        };
    }
}

#[cfg(test)]
mod tests {
    use super::find;

    fn captures(text: &str, pattern: &str) -> Option<Vec<String>> {
        find(text, pattern).map(|m| m.captures)
    }

    #[test]
    fn classes_sets_and_quantifiers_match_as_in_lua() {
        assert_eq!(
            captures("+12.5% to fire", "^([%+%-][%d%.]+)%%? to (%a+)$"),
            Some(vec!["+12.5".to_owned(), "fire".to_owned()])
        );
        assert_eq!(captures("a-b", "^([%a%-' ]*)$"), Some(vec!["a-b".into()]));
        assert_eq!(captures("x 12 y", "(%d+)"), Some(vec!["12".into()]));
        assert!(captures("twelve", "^(%d+)").is_none());
    }

    #[test]
    fn lazy_and_optional_items_backtrack() {
        assert_eq!(
            captures("cast a b in the past 4", "^cast (.-) in the past (%d+)$"),
            Some(vec!["a b".to_owned(), "4".to_owned()])
        );
        assert!(find("gains", "^gains?$").is_some());
        assert!(find("gain", "^gains?$").is_some());
    }

    #[test]
    fn a_match_reports_its_position() {
        let found = find("deal damage per 10 rage", "per (%d+) rage").map(|m| (m.start, m.end));
        assert_eq!(found, Some((12, 23)));
    }
}
