//! The words of a search query and the test of each word.

use super::pattern::{LineTest, escape_len};
use super::subject::Subject;
use crate::layout::NodeStyle;

/// A test of the state or the kind of a node (`is:` words).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flag {
    Allocated,
    Unallocated,
    Cluster,
    Kind(NodeStyle),
}

impl Flag {
    fn named(name: &str) -> Option<Self> {
        Some(match name.to_ascii_lowercase().as_str() {
            "allocated" => Self::Allocated,
            "unallocated" => Self::Unallocated,
            "cluster" => Self::Cluster,
            "keystone" => Self::Kind(NodeStyle::Keystone),
            "mastery" => Self::Kind(NodeStyle::Mastery),
            "notable" => Self::Kind(NodeStyle::Notable),
            "small" => Self::Kind(NodeStyle::Normal),
            "socket" => Self::Kind(NodeStyle::Socket),
            _ => return None,
        })
    }
}

/// The test of one word against the lines and the state of a node.
#[derive(Debug, Clone)]
enum SubjectTest {
    /// A name or a stat line passes.
    AnyLine(LineTest),
    /// A name passes (`name:`).
    Name(LineTest),
    /// A stat line passes (`stat:`).
    Stat(LineTest),
    /// A recipe line passes (`oil:`, `emotion:`, `distilled:`).
    Recipe(LineTest),
    /// The node has the flag (`is:`).
    Flag(Flag),
}

impl SubjectTest {
    fn matches(&self, subject: &Subject) -> bool {
        match self {
            Self::AnyLine(test) => subject.names.any(test) || subject.stats.any(test),
            Self::Name(test) => subject.names.any(test),
            Self::Stat(test) => subject.stats.any(test),
            Self::Recipe(test) => subject.recipes.any(test),
            Self::Flag(flag) => match flag {
                Flag::Allocated => subject.allocated,
                Flag::Unallocated => !subject.allocated,
                Flag::Cluster => subject.cluster,
                Flag::Kind(kind) => subject.kind == *kind,
            },
        }
    }
}

/// One search word. A negated term matches the nodes that its test rejects.
#[derive(Debug, Clone)]
pub(super) struct Term {
    negate: bool,
    test: SubjectTest,
}

impl Term {
    /// Whether the node passes the term.
    pub(super) fn matches(&self, subject: &Subject) -> bool {
        self.test.matches(subject) != self.negate
    }

    /// The term of `word`. A leading `-` or `!` negates a word that has more after it. `None`
    /// for a word without a test, such as `""` or `name:`.
    pub(super) fn parse(word: &str) -> Option<Self> {
        let body = word
            .strip_prefix(['-', '!'])
            .filter(|body| !body.is_empty())
            .unwrap_or(word);
        Some(Self {
            negate: body.len() != word.len(),
            test: word_test(body)?,
        })
    }
}

/// The fields that a `field:value` word can name, without regard to case.
const FIELDS: [&str; 6] = ["distilled", "emotion", "is", "name", "oil", "stat"];

fn word_test(word: &str) -> Option<SubjectTest> {
    let field = word
        .split_once(':')
        .filter(|(field, _)| FIELDS.iter().any(|name| name.eq_ignore_ascii_case(field)));
    let Some((field, value)) = field else {
        return line_test(word).map(SubjectTest::AnyLine);
    };
    if value.is_empty() {
        return None;
    }
    let field = field.to_ascii_lowercase();
    if field == "is" {
        let flag = Flag::named(value).map(SubjectTest::Flag);
        return Some(flag.unwrap_or_else(|| SubjectTest::AnyLine(LineTest::text(word))));
    }
    let test = line_test(value)?;
    Some(match field.as_str() {
        "name" => SubjectTest::Name(test),
        "stat" => SubjectTest::Stat(test),
        _ => SubjectTest::Recipe(test),
    })
}

/// The text between the quotes of a `"phrase"`, with its escapes removed. `None` when `value`
/// is not a phrase.
fn unquoted(value: &str) -> Option<String> {
    let inner = value.strip_prefix('"')?.strip_suffix('"')?;
    let mut text = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => text.push(chars.next()?),
            '"' => return None,
            c => text.push(c),
        }
    }
    Some(text)
}

/// The pattern and the flags of a `/pattern/flags` word.
fn regex_parts(value: &str) -> Option<(&str, &str)> {
    let body = value.strip_prefix('/')?;
    let (pattern, flags) = body.rsplit_once('/')?;
    let is_flag = |c: char| "gimsu".contains(c.to_ascii_lowercase());
    (!pattern.is_empty() && flags.chars().all(is_flag)).then_some((pattern, flags))
}

/// The line test of a quoted phrase, a `/pattern/flags` word, or plain text. Quoted phrases
/// match as text, as in upstream `PassiveTreeView.lua`. `None` for an empty phrase.
fn line_test(value: &str) -> Option<LineTest> {
    if let Some(phrase) = unquoted(value) {
        return (!phrase.is_empty()).then(|| LineTest::text(&phrase));
    }
    Some(match regex_parts(value) {
        Some((pattern, flags)) => LineTest::pattern(pattern, flags),
        None => LineTest::text(value),
    })
}

/// A word or a comma of a query.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Token<'a> {
    /// A comma, which starts the next alternative.
    Comma,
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

/// Whether `c` ends a word.
fn ends_word(c: char) -> bool {
    c.is_whitespace() || c == ','
}

/// The length of the `/pattern/flags` word at the start of `rest`. The word ends at the flags
/// after its closing `/`, before a space, a comma, or the end of the query.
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

/// The length of the phrase or the pattern at the start of `rest`, after an optional `-` or `!`
/// and an optional `field:` prefix.
fn quoted_word_len(rest: &str) -> Option<usize> {
    let sign = usize::from(rest.starts_with(['-', '!']));
    let after_sign = rest.get(sign..)?;
    let letters = after_sign
        .bytes()
        .take_while(u8::is_ascii_alphabetic)
        .count();
    if letters > 0 && after_sign.as_bytes().get(letters) == Some(&b':') {
        let prefix = sign + letters + 1;
        if let Some(len) = rest.get(prefix..).and_then(body_len) {
            return Some(prefix + len);
        }
    }
    body_len(after_sign).map(|len| sign + len)
}

/// The commas and the words of a query. A word is a quoted phrase or a `/pattern/flags` word,
/// each with an optional sign and field prefix, or else any text up to a space or a comma.
pub(super) fn tokens(query: &str) -> impl Iterator<Item = Token<'_>> {
    let mut rest = query;
    std::iter::from_fn(move || {
        rest = rest.trim_start();
        let first = rest.chars().next()?;
        if first == ',' {
            rest = rest.get(1..)?;
            return Some(Token::Comma);
        }
        let len =
            quoted_word_len(rest).unwrap_or_else(|| rest.find(ends_word).unwrap_or(rest.len()));
        let (word, tail) = rest.split_at_checked(len)?;
        rest = tail;
        Some(Token::Word(word))
    })
}

#[cfg(test)]
mod tests {
    use super::Token::{Comma, Word};
    use super::{Token, tokens};

    fn all(query: &str) -> Vec<Token<'_>> {
        tokens(query).collect()
    }

    #[test]
    fn splits_words_phrases_patterns_and_commas() {
        assert_eq!(
            all(r#"a -name:"b c",/d e/gi "f\"g"h"#),
            [
                Word("a"),
                Word(r#"-name:"b c""#),
                Comma,
                Word("/d e/gi"),
                Word(r#""f\"g""#),
                Word("h"),
            ]
        );
        assert_eq!(all("/a b/i, x"), [Word("/a b/i"), Comma, Word("x")]);
        assert_eq!(all("/a/k /[/"), [Word("/a/k"), Word("/[/")]);
        assert_eq!(all("--\"x\" , "), [Word("--\"x\""), Comma]);
    }
}
