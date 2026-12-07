//! Phrase scanning and template matching, replacing `PoB`'s Lua `scan` and patterns.

mod index;

use std::iter::successors;

pub(super) use index::{PhraseIndex, TemplateIndex};

/// A table entry that is found by a literal phrase.
pub(super) trait Phrase {
    /// Returns the literal text to look for.
    fn phrase(&self) -> &'static str;
}

/// Result of a successful scan: the matched entry and the line without the match.
pub(super) struct Scanned<'a, T> {
    /// Matched table entry.
    pub entry: &'a T,
    /// Line with the matched span removed.
    pub rest: String,
    /// Byte offset where the match starts.
    pub start: usize,
    /// Byte offset where the match ends.
    pub end: usize,
}

/// Removes the byte range `start..end` from `line`.
pub(super) fn cut(line: &str, start: usize, end: usize) -> String {
    format!("{}{}", &line[..start], &line[end..])
}

/// Values captured by [`match_template`].
#[derive(Debug, Default, Clone)]
pub(super) struct Captures {
    /// Numbers in template order.
    pub nums: Vec<f64>,
    /// Words and text spans in template order.
    pub texts: Vec<String>,
}

/// One piece of a template.
enum Token<'t> {
    Lit(&'t str),
    /// `#`: unsigned number.
    Unsigned,
    /// `$`: number with a required sign.
    Signed,
    /// `~`: number with an optional sign.
    AnySign,
    /// `@`: run of letters.
    Word,
    /// `*`: text up to the next literal, or the rest of the line.
    Text,
}

/// Splits a template into tokens one at a time, so a mismatch at the first token costs no
/// allocation.
struct Tokens<'t> {
    rest: &'t str,
}

impl<'t> Iterator for Tokens<'t> {
    type Item = Token<'t>;

    fn next(&mut self) -> Option<Token<'t>> {
        let first = self.rest.chars().next()?;
        let token = match first {
            '#' => Token::Unsigned,
            '$' => Token::Signed,
            '~' => Token::AnySign,
            '@' => Token::Word,
            '*' => Token::Text,
            _ => {
                let (lit, rest) = self.rest.split_at(leading_literal(self.rest).len());
                self.rest = rest;
                return Some(Token::Lit(lit));
            }
        };
        self.rest = &self.rest[first.len_utf8()..];
        Some(token)
    }
}

/// Reads a number at the start of `s`. Returns the value and the byte length used.
pub(super) fn take_number(s: &str, sign: Option<bool>) -> Option<(f64, usize)> {
    let bytes = s.as_bytes();
    let mut i = 0;
    let signed = matches!(bytes.first(), Some(b'+' | b'-'));
    match (sign, signed) {
        (Some(true), false) | (Some(false), true) => return None,
        (_, true) => i = 1,
        _ => {}
    }
    let digits_start = i;
    while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
        i += 1;
    }
    let digits = s[digits_start..i].trim_end_matches('.');
    if digits.is_empty() || !digits.as_bytes()[0].is_ascii_digit() {
        return None;
    }
    let value: f64 = digits.parse().ok()?;
    let value = if bytes[0] == b'-' { -value } else { value };
    Some((value, digits_start + digits.len()))
}

/// Matches `template` at the start of `s`. Returns the captures and the bytes consumed.
///
/// Template syntax: `#` unsigned number, `$` signed number, `~` optionally signed number,
/// `@` word, `*` lazy text, anything else is literal.
pub(super) fn match_template(s: &str, template: &str) -> Option<(Captures, usize)> {
    let mut tokens = Tokens { rest: template }.peekable();
    let mut caps = Captures::default();
    let mut pos = 0;
    while let Some(token) = tokens.next() {
        let rest = &s[pos..];
        match token {
            Token::Lit(lit) => {
                rest.starts_with(lit).then_some(())?;
                pos += lit.len();
            }
            Token::Unsigned | Token::Signed | Token::AnySign => {
                let sign = match token {
                    Token::Unsigned => Some(false),
                    Token::Signed => Some(true),
                    _ => None,
                };
                let (value, used) = take_number(rest, sign)?;
                caps.nums.push(value);
                pos += used;
            }
            Token::Word => {
                let used = rest
                    .find(|c: char| !c.is_alphabetic())
                    .unwrap_or(rest.len());
                (used > 0).then_some(())?;
                caps.texts.push(rest[..used].to_owned());
                pos += used;
            }
            Token::Text => {
                let used = match tokens.peek() {
                    Some(Token::Lit(lit)) => rest.find(lit)?,
                    _ => rest.len(),
                };
                (used > 0).then_some(())?;
                caps.texts.push(rest[..used].to_owned());
                pos += used;
            }
        }
    }
    Some((caps, pos))
}

/// The literal text of `template` before its first capture.
pub(super) fn leading_literal(template: &str) -> &str {
    let end = template
        .find(['#', '$', '~', '@', '*'])
        .unwrap_or(template.len());
    &template[..end]
}

/// Finds the first position of `s` where `template` matches. Returns captures, start, and end.
pub(super) fn find_template(
    s: &str,
    template: &str,
    anchored: bool,
) -> Option<(Captures, usize, usize)> {
    let at = |start: usize| {
        match_template(&s[start..], template).map(|(caps, used)| (caps, start, start + used))
    };
    if anchored {
        return at(0);
    }
    // Only try positions where the first token can match.
    match template.bytes().next() {
        Some(b'#') => positions(s, |b| b.is_ascii_digit()).find_map(at),
        Some(b'$') => positions(s, |b| matches!(b, b'+' | b'-')).find_map(at),
        Some(b'~') => positions(s, |b| b.is_ascii_digit() || matches!(b, b'+' | b'-')).find_map(at),
        Some(b'@' | b'*') | None => s.char_indices().find_map(|(start, _)| at(start)),
        Some(_) => occurrences(s, leading_literal(template)).find_map(at),
    }
}

/// Positions of the ASCII bytes of `s` that `wanted` accepts.
fn positions(s: &str, wanted: impl Fn(u8) -> bool) -> impl Iterator<Item = usize> {
    s.bytes()
        .enumerate()
        .filter_map(move |(i, b)| wanted(b).then_some(i))
}

/// Start positions of every occurrence of the non-empty `literal`, including overlapping ones.
fn occurrences<'a>(s: &'a str, literal: &'a str) -> impl Iterator<Item = usize> + 'a {
    let step = literal.chars().next().map_or(1, char::len_utf8);
    successors(s.find(literal), move |&at| {
        let from = at + step;
        s[from..].find(literal).map(|i| from + i)
    })
}
