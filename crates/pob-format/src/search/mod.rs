//! The search syntax of every search field and long drop-down.
//!
//! A subject matches when it passes every word; a word matches a line without regard to case.
//! `|` or `,` separates alternatives, and `(fire|cold) resistance` groups them. A word can be a
//! `"quoted phrase"` or a `/pattern/flags` regular expression, and a leading `-` or `!` negates a
//! word or a group. A `field:` prefix limits a word or a group to one field, and `is:` tests a
//! flag, for the fields and flags of each search ([`SearchSyntax`]). Other prefixes are text.

mod fuzzy;
mod parse;
mod pattern;
#[cfg(test)]
mod tests;
mod tokens;

pub use self::pattern::LineTest;

/// The help text of each search box.
pub const SYNTAX_HELP: &str = "\
Every word must match: fire resistance
| or a comma separates alternatives: fire | cold
Parentheses group alternatives: (fire|cold) resistance
\"Quotes\" match exact text: \"fire resistance\"
-word or !word excludes a word or a group: -minion
/regex/ matches a regular expression: /^\\d+% increased/
Some lists have fields and flags: name:, stat:, is:notable";

/// The fields and the flags of one search, in lower case.
#[derive(Debug, Clone, Copy, Default)]
pub struct SearchSyntax {
    /// The names of the fields that a `field:` prefix can name.
    pub fields: &'static [&'static str],
    /// The names of the flags that an `is:` word can test.
    pub flags: &'static [&'static str],
}

/// One thing that a search tests, such as a list row.
pub trait Subject {
    /// Whether a line of `field`, or of any field for `None`, passes `test`. `field` is one of
    /// the fields of the syntax.
    fn any_line(&self, field: Option<&'static str>, test: &LineTest) -> bool;

    /// How far the closest line of `field`, or of any field for `None`, is from `test`. A subject
    /// that a close match can find overrides it with [`LineTest::distance`] of its lines.
    fn line_distance(&self, field: Option<&'static str>, test: &LineTest) -> Option<u32> {
        self.any_line(field, test).then_some(0)
    }

    /// Whether the subject has `flag`, one of the flags of the syntax.
    fn has_flag(&self, flag: &'static str) -> bool {
        let _ = flag;
        false
    }
}

/// Lines without fields or flags.
struct Lines<'a, S>(&'a [S]);

impl<S: AsRef<str>> Subject for Lines<'_, S> {
    fn any_line(&self, _: Option<&'static str>, test: &LineTest) -> bool {
        self.0.iter().any(|line| test.matches(line.as_ref()))
    }
}

/// A parsed search query.
#[derive(Debug, Clone, Default)]
pub struct SearchQuery {
    root: Option<parse::Node>,
}

impl SearchQuery {
    /// The query of `text`, without fields or flags.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        Self::parse_with(text, &SearchSyntax::default())
    }

    /// The query of `text` with the fields and the flags of `syntax`.
    #[must_use]
    pub fn parse_with(text: &str, syntax: &SearchSyntax) -> Self {
        Self {
            root: parse::parse(text, syntax),
        }
    }

    /// Whether the query has no word. An empty query matches every subject.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.root.is_none()
    }

    /// Whether `subject` passes the query.
    #[must_use]
    pub fn matches<S: Subject + ?Sized>(&self, subject: &S) -> bool {
        self.root.as_ref().is_none_or(|root| root.matches(subject))
    }

    /// How far `subject` is from the query: 0 when it passes ([`SearchQuery::matches`]), and more
    /// when plain words are only close to its lines. `None` when it is not close.
    #[must_use]
    pub fn distance<S: Subject + ?Sized>(&self, subject: &S) -> Option<u32> {
        self.root
            .as_ref()
            .map_or(Some(0), |root| root.distance(subject))
    }

    /// Whether `lines` pass the query. Each word must match one of the lines.
    #[must_use]
    pub fn matches_text<S: AsRef<str>>(&self, lines: &[S]) -> bool {
        self.matches(&Lines(lines))
    }
}
