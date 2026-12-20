//! The tokens of a search query: words, alternative separators, and groups.

use crate::search::pattern::escape_len;

/// A token of a query.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Token<'a> {
    /// A `|` or a `,`, which starts the next alternative.
    Or,
    /// A `(` that opens a group, with an optional `-` or `!` and an optional `field:` prefix.
    Open {
        /// Whether a `-` or `!` negates the group.
        negate: bool,
        /// The field before the `(`, or empty.
        field: &'a str,
    },
    /// A `)` that closes a group.
    Close,
    /// A word.
    Word(&'a str),
}

/// The length of the quoted phrase at the start of `rest`.
fn phrase_len(rest: &str) -> Option<usize> {
    let mut at = 1;
    loop {
        let tail = rest.get(at..)?;
        match tail.chars().next()? {
            '"' => return Some(at + 1),
            '\\' => at += escape_len(tail)?,
            c => at += c.len_utf8(),
        }
    }
}

/// Whether `c` ends a plain word.
fn ends_word(c: char) -> bool {
    c.is_whitespace() || matches!(c, ',' | '|' | '(' | ')')
}

/// The length of the `/pattern/flags` word at the start of `rest`. The word ends at the flags
/// after its closing `/`, before a character that ends a word or the end of the query.
fn regex_len(rest: &str) -> Option<usize> {
    let mut at = 1;
    loop {
        let tail = rest.get(at..)?;
        match tail.chars().next()? {
            '/' if at > 1 => break,
            '/' => return None,
            '\\' => at += escape_len(tail)?,
            c => at += c.len_utf8(),
        }
    }
    let after = rest.get(at + 1..)?;
    let flags = after
        .find(|c: char| !"gimsuGIMSU".contains(c))
        .unwrap_or(after.len());
    let next = after.get(flags..)?.chars().next();
    next.is_none_or(ends_word).then_some(at + 1 + flags)
}

/// The length of the phrase or the pattern at the start of `rest`.
fn body_len(rest: &str) -> Option<usize> {
    match rest.chars().next()? {
        '"' => phrase_len(rest),
        '/' => regex_len(rest),
        _ => None,
    }
}

/// The length of an optional `-` or `!` and an optional `field:` at the start of `rest`, and
/// the length of the sign.
fn prefix_len(rest: &str) -> (usize, usize) {
    let sign = usize::from(rest.starts_with(['-', '!']));
    let letters = rest
        .bytes()
        .skip(sign)
        .take_while(u8::is_ascii_alphabetic)
        .count();
    if letters > 0 && rest.as_bytes().get(sign + letters) == Some(&b':') {
        (sign + letters + 1, sign)
    } else {
        (sign, sign)
    }
}

/// The length of the phrase or the pattern at the start of `rest`, after an optional `-` or `!`
/// and an optional `field:` prefix.
fn quoted_word_len(rest: &str) -> Option<usize> {
    let (prefix, sign) = prefix_len(rest);
    [prefix, sign]
        .into_iter()
        .find_map(|start| rest.get(start..).and_then(body_len).map(|len| start + len))
}

/// The group opener at the start of `rest` and its length: an optional `-` or `!`, an optional
/// `field:`, and a `(`.
fn open_group(rest: &str) -> Option<(Token<'_>, usize)> {
    let (prefix, sign) = prefix_len(rest);
    [prefix, sign].into_iter().find_map(|start| {
        (rest.as_bytes().get(start) == Some(&b'(')).then(|| {
            let field = rest.get(sign..start).unwrap_or_default();
            let field = field.strip_suffix(':').unwrap_or(field);
            let token = Token::Open {
                negate: sign > 0,
                field,
            };
            (token, start + 1)
        })
    })
}

/// The tokens of a query. A word is a quoted phrase or a `/pattern/flags` word, each with an
/// optional sign and field prefix, or else any text up to a space, `,`, `|`, `(`, or `)`.
pub(crate) fn tokens(query: &str) -> impl Iterator<Item = Token<'_>> {
    let mut rest = query;
    std::iter::from_fn(move || {
        rest = rest.trim_start();
        let (token, len) = match rest.chars().next()? {
            ',' | '|' => (Token::Or, 1),
            ')' => (Token::Close, 1),
            _ => open_group(rest).unwrap_or_else(|| {
                let len = quoted_word_len(rest)
                    .unwrap_or_else(|| rest.find(ends_word).unwrap_or(rest.len()));
                // A word has at least one character, so each token moves the query on.
                let len = len.max(rest.chars().next().map_or(1, char::len_utf8));
                (Token::Word(rest.get(..len).unwrap_or(rest)), len)
            }),
        };
        rest = rest.get(len..).unwrap_or_default();
        Some(token)
    })
}

#[cfg(test)]
mod tests {
    use super::Token::{Close, Open, Or, Word};
    use super::{Token, tokens};

    fn all(query: &str) -> Vec<Token<'_>> {
        tokens(query).collect()
    }

    #[test]
    fn splits_words_phrases_patterns_and_separators() {
        assert_eq!(
            all(r#"a -name:"b c",/d e/gi "f\"g"h"#),
            [
                Word("a"),
                Word(r#"-name:"b c""#),
                Or,
                Word("/d e/gi"),
                Word(r#""f\"g""#),
                Word("h"),
            ]
        );
        assert_eq!(all("/a b/i, x"), [Word("/a b/i"), Or, Word("x")]);
        assert_eq!(all("/a/k /[/"), [Word("/a/k"), Word("/[/")]);
        assert_eq!(all("--\"x\" , "), [Word("--\"x\""), Or]);
        assert_eq!(all("a|b"), [Word("a"), Or, Word("b")]);
        assert_eq!(all("/a|b/"), [Word("/a|b/")]);
    }

    #[test]
    fn splits_groups_with_signs_and_fields() {
        let open = |negate, field| Open { negate, field };
        assert_eq!(
            all("(fire|cold) res"),
            [
                open(false, ""),
                Word("fire"),
                Or,
                Word("cold"),
                Close,
                Word("res"),
            ]
        );
        assert_eq!(
            all("-name:(a) !(b)c"),
            [
                open(true, "name"),
                Word("a"),
                Close,
                open(true, ""),
                Word("b"),
                Close,
                Word("c"),
            ]
        );
        assert_eq!(all("a(b)"), [Word("a"), open(false, ""), Word("b"), Close]);
        assert_eq!(all(r#""(a|b)""#), [Word(r#""(a|b)""#)]);
        assert_eq!(all("-"), [Word("-")]);
    }
}
