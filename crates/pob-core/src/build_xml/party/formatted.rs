//! Modifier lines of the party boxes (upstream `modLib.parseFormattedSourceMod`).
//!
//! A line is `value|source|name|type|flags|keywordFlags|tags`, as upstream
//! `modLib.formatSourceMod` writes it.

use std::collections::BTreeMap;

/// The value of a [`FormattedMod`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FormattedValue {
    /// The text `true`.
    True,
    /// A number. Text that is not a number is 0, as upstream.
    Number(f64),
}

/// A value of a tag field. Upstream keeps all values as text, except `true` and `threshold`.
#[derive(Debug, Clone, PartialEq)]
pub enum TagValue {
    /// The text `true`.
    True,
    /// The value of `threshold`.
    Number(f64),
    /// Any other value.
    Text(String),
}

/// A modifier line of a party box.
#[derive(Debug, Clone, PartialEq)]
pub struct FormattedMod {
    /// Value.
    pub value: FormattedValue,
    /// Source, for example `Skill:Hatred`.
    pub source: String,
    /// Modifier name.
    pub name: String,
    /// Modifier type, for example `INC`.
    pub mod_type: String,
    /// Name of the `ModFlag`. Upstream reads one name only, so a list of names gives no flags.
    pub flags: String,
    /// Name of the `KeywordFlag`, with the same rule as `flags`.
    pub keyword_flags: String,
    /// Tags, each a map of field names to values. `type` is a field.
    pub tags: Vec<BTreeMap<String, TagValue>>,
}

impl FormattedMod {
    /// Reads a line. `None` when it has fewer than four fields.
    #[must_use]
    pub fn parse(line: &str) -> Option<Self> {
        let fields = lua_fields(line, '|');
        if fields.len() < 4 {
            return None;
        }
        let field = |i: usize| fields.get(i).copied().unwrap_or_default();
        let value = if field(0) == "true" {
            FormattedValue::True
        } else {
            FormattedValue::Number(lua_number(field(0)).unwrap_or(0.0))
        };
        Some(Self {
            value,
            source: field(1).to_owned(),
            name: field(2).to_owned(),
            mod_type: field(3).to_owned(),
            flags: field(4).to_owned(),
            keyword_flags: field(5).to_owned(),
            tags: parse_tags(fields.get(6).copied()),
        })
    }

    /// The value as a number. `true` is 1.
    #[must_use]
    pub const fn number(&self) -> f64 {
        match self.value {
            FormattedValue::True => 1.0,
            FormattedValue::Number(n) => n,
        }
    }

    /// The tags whose `type` is `tag_type`.
    pub fn tags_of<'a>(
        &'a self,
        tag_type: &'a str,
    ) -> impl Iterator<Item = &'a BTreeMap<String, TagValue>> {
        self.tags
            .iter()
            .filter(move |tag| tag.get("type").is_some_and(|t| t.is_text(tag_type)))
    }
}

impl TagValue {
    /// Whether the value is the text `text`.
    #[must_use]
    pub fn is_text(&self, text: &str) -> bool {
        matches!(self, Self::Text(t) if t == text)
    }

    /// The text of a text value.
    #[must_use]
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(t) => Some(t),
            _ => None,
        }
    }
}

/// Splits as `text:gmatch("([^|]*)|?")` does: an empty match at the end is a last field.
fn lua_fields(text: &str, separator: char) -> Vec<&str> {
    let mut fields: Vec<&str> = text.split(separator).collect();
    // After a final separator, Lua yields one empty match; after text, it yields one more.
    if !text.ends_with(separator) {
        fields.push("");
    }
    fields
}

/// Lua `tonumber` of a decimal text.
pub(super) fn lua_number(text: &str) -> Option<f64> {
    let text = text.trim();
    let lower = text.to_ascii_lowercase();
    if lower.contains("inf") || lower.contains("nan") {
        return None;
    }
    text.parse().ok()
}

/// Upstream `modLib.parseTags`.
fn parse_tags(text: Option<&str>) -> Vec<BTreeMap<String, TagValue>> {
    let Some(text) = text.filter(|t| *t != "-") else {
        return Vec::new();
    };
    text.split(',')
        .filter(|group| !group.is_empty())
        .map(|group| {
            group
                .split('/')
                .filter_map(|tag| {
                    let (name, value) = tag.split_once('=')?;
                    // `^(%a+)=(.+)`: the name has letters only, and the value is not empty.
                    if name.is_empty()
                        || !name.chars().all(|c| c.is_ascii_alphabetic())
                        || value.is_empty()
                    {
                        return None;
                    }
                    let value = if name == "threshold" {
                        // A `threshold` that is not a number is `nil`.
                        TagValue::Number(lua_number(value)?)
                    } else if value == "true" {
                        TagValue::True
                    } else {
                        TagValue::Text(value.to_owned())
                    };
                    Some((name.to_owned(), value))
                })
                .collect()
        })
        .collect()
}
