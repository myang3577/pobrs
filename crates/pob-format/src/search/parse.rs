//! The parse of the tokens of a query into a tree of tests.

use crate::search::pattern::LineTest;
use crate::search::tokens::{Token, tokens};
use crate::search::{SearchSyntax, Subject};

/// The deepest group. Deeper groups join the group that holds them, so that a query cannot
/// overflow the stack.
const MAX_DEPTH: usize = 32;

/// The field of `is:` words, which test flags.
const FLAG_FIELD: &str = "is";

/// The test of one word.
#[derive(Debug, Clone)]
pub(crate) enum WordTest {
    /// A line of the field, or of any field, passes.
    Line(Option<&'static str>, LineTest),
    /// The subject has the flag (`is:`).
    Flag(&'static str),
}

/// A node of the tree of tests of a query.
#[derive(Debug, Clone)]
pub(crate) enum Node {
    Word(WordTest),
    All(Vec<Node>),
    Any(Vec<Node>),
    Not(Box<Node>),
}

impl Node {
    pub(crate) fn matches<S: Subject + ?Sized>(&self, subject: &S) -> bool {
        match self {
            Self::Word(WordTest::Line(field, test)) => subject.any_line(*field, test),
            Self::Word(WordTest::Flag(flag)) => subject.has_flag(flag),
            Self::All(nodes) => nodes.iter().all(|node| node.matches(subject)),
            Self::Any(nodes) => nodes.iter().any(|node| node.matches(subject)),
            Self::Not(node) => !node.matches(subject),
        }
    }

    /// How far `subject` is from the tests. A negated node needs an exact match, so that a close
    /// line excludes nothing.
    pub(crate) fn distance<S: Subject + ?Sized>(&self, subject: &S) -> Option<u32> {
        match self {
            Self::Word(WordTest::Line(field, test)) => subject.line_distance(*field, test),
            Self::Word(WordTest::Flag(_)) | Self::Not(_) => self.matches(subject).then_some(0),
            Self::All(nodes) => nodes.iter().map(|node| node.distance(subject)).sum(),
            Self::Any(nodes) => nodes.iter().filter_map(|node| node.distance(subject)).min(),
        }
    }

    /// The node that needs every node of `nodes`. `None` when `nodes` is empty.
    fn all(mut nodes: Vec<Self>) -> Option<Self> {
        match nodes.len() {
            0 => None,
            1 => nodes.pop(),
            _ => Some(Self::All(nodes)),
        }
    }

    /// The node that needs one node of `nodes`. `None` when `nodes` is empty.
    fn any(mut nodes: Vec<Self>) -> Option<Self> {
        match nodes.len() {
            0 => None,
            1 => nodes.pop(),
            _ => Some(Self::Any(nodes)),
        }
    }
}

/// The tree of tests of `query`. `None` for a query without a word.
pub(crate) fn parse(query: &str, syntax: &SearchSyntax) -> Option<Node> {
    let mut parser = Parser {
        tokens: tokens(query),
        syntax,
        flattened: 0,
    };
    parser.alternatives(None, 0)
}

struct Parser<'s, I> {
    tokens: I,
    syntax: &'s SearchSyntax,
    /// The open groups past [`MAX_DEPTH`].
    flattened: usize,
}

impl<'a, I: Iterator<Item = Token<'a>>> Parser<'_, I> {
    /// The alternatives up to the `)` of the group at `depth`, or up to the end of the query.
    /// Words without a field of their own take `field`.
    fn alternatives(&mut self, field: Option<&'static str>, depth: usize) -> Option<Node> {
        let mut alternatives = Vec::new();
        let mut words = Vec::new();
        while let Some(token) = self.tokens.next() {
            match token {
                Token::Or => alternatives.extend(Node::all(std::mem::take(&mut words))),
                Token::Close if self.flattened > 0 => self.flattened -= 1,
                // A `)` without its `(` closes nothing.
                Token::Close if depth == 0 => {}
                Token::Close => break,
                Token::Open { .. } if depth >= MAX_DEPTH => self.flattened += 1,
                Token::Open {
                    negate,
                    field: name,
                } => {
                    let known = (!name.is_empty()).then(|| self.field(name)).flatten();
                    let inner = known.or(field);
                    let mut group = Vec::new();
                    if !name.is_empty() && known.is_none() {
                        let literal = format!("{name}:");
                        group.extend(self.word(&literal, field));
                    }
                    group.extend(self.alternatives(inner, depth + 1));
                    if let Some(node) = Node::all(group) {
                        words.push(negated(node, negate));
                    }
                }
                Token::Word(word) => words.extend(self.word(word, field)),
            }
        }
        alternatives.extend(Node::all(words));
        Node::any(alternatives)
    }

    /// The field of the syntax named `name`, without regard to case.
    fn field(&self, name: &str) -> Option<&'static str> {
        if !self.syntax.flags.is_empty() && name.eq_ignore_ascii_case(FLAG_FIELD) {
            return Some(FLAG_FIELD);
        }
        self.syntax
            .fields
            .iter()
            .copied()
            .find(|field| field.eq_ignore_ascii_case(name))
    }

    /// The node of `word`. A leading `-` or `!` negates a word that has more after it. `None`
    /// for a word without a test, such as `""` or `name:`.
    fn word(&self, word: &str, field: Option<&'static str>) -> Option<Node> {
        let body = word
            .strip_prefix(['-', '!'])
            .filter(|body| !body.is_empty())
            .unwrap_or(word);
        let own = body
            .split_once(':')
            .and_then(|(name, value)| Some((self.field(name)?, value)));
        let (field, value) = match own {
            Some((field, value)) => (Some(field), value),
            None => (field, body),
        };
        let test = if field == Some(FLAG_FIELD) {
            self.flag(body, value)?
        } else {
            WordTest::Line(field, line_test(value)?)
        };
        Some(negated(Node::Word(test), body.len() != word.len()))
    }

    /// The test of the flag `value` of the `is:` word `body`. A word that names no flag matches
    /// as text.
    fn flag(&self, body: &str, value: &str) -> Option<WordTest> {
        if value.is_empty() {
            return None;
        }
        let flag = self
            .syntax
            .flags
            .iter()
            .copied()
            .find(|flag| flag.eq_ignore_ascii_case(value));
        Some(flag.map_or_else(
            || WordTest::Line(None, LineTest::text(body)),
            WordTest::Flag,
        ))
    }
}

fn negated(node: Node, negate: bool) -> Node {
    if negate {
        Node::Not(Box::new(node))
    } else {
        node
    }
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

/// The line test of a quoted phrase, a `/pattern/flags` word, or plain text. `None` for an
/// empty word or phrase.
fn line_test(value: &str) -> Option<LineTest> {
    if let Some(phrase) = unquoted(value) {
        return (!phrase.is_empty()).then(|| LineTest::text(&phrase));
    }
    if value.is_empty() {
        return None;
    }
    Some(match regex_parts(value) {
        Some((pattern, flags)) => LineTest::pattern(pattern, flags),
        None => LineTest::word(value),
    })
}
