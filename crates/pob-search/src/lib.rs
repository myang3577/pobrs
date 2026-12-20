//! The search syntax of every search box and long drop-down.
//!
//! A query has words, and a subject matches when it passes every word. A word matches a line of
//! the subject without regard to case. `|` or `,` separates alternatives, and the subject must
//! pass one of them. `(` and `)` group alternatives inside a query, so `(fire|cold) resistance`
//! needs `resistance` and one of `fire` and `cold`. A word can be a `"quoted phrase"` or a
//! `/pattern/flags` regular expression. A leading `-` or `!` negates a word or a group.
//!
//! A search can have fields and flags ([`SearchSyntax`]). A `field:` prefix limits a word or a
//! group to the lines of one field, and `is:` tests a flag, such as `is:notable`. A prefix that
//! the search does not know is a part of the word.

mod parse;
mod pattern;
mod tokens;
#[cfg(test)]
mod tests;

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

    /// Whether `lines` pass the query. Each word must match one of the lines.
    #[must_use]
    pub fn matches_text<S: AsRef<str>>(&self, lines: &[S]) -> bool {
        self.matches(&Lines(lines))
    }
}
