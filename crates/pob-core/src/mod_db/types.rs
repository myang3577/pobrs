//! Core modifier types: [`Mod`], [`ModType`], and [`ModValue`].

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::flags::{KeywordFlags, ModFlags};
use super::tags::ModTag;

/// Modifier kind, with `PoB`'s upper-case names in serialized form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ModType {
    /// Additive base value.
    Base,
    /// Additive percentage increase.
    Inc,
    /// Multiplicative percentage.
    More,
    /// Replaces the computed value.
    Override,
    /// Boolean flag.
    Flag,
    /// Entry in a list of values.
    List,
    /// Maximum of the values.
    Max,
    /// Minimum of the values.
    Min,
}

impl ModType {
    /// The `PoB` upper-case name of the type, such as `BASE`.
    #[must_use]
    pub const fn pob_name(self) -> &'static str {
        match self {
            Self::Base => "BASE",
            Self::Inc => "INC",
            Self::More => "MORE",
            Self::Override => "OVERRIDE",
            Self::Flag => "FLAG",
            Self::List => "LIST",
            Self::Max => "MAX",
            Self::Min => "MIN",
        }
    }

    /// Parses a `PoB` upper-case modifier type name (`BASE`, `INC`, `MORE`, etc.).
    #[must_use]
    pub fn from_pob_name(name: &str) -> Option<Self> {
        Some(match name {
            "BASE" => Self::Base,
            "INC" => Self::Inc,
            "MORE" => Self::More,
            "OVERRIDE" => Self::Override,
            "FLAG" => Self::Flag,
            "LIST" => Self::List,
            "MAX" => Self::Max,
            "MIN" => Self::Min,
            _ => return None,
        })
    }
}

/// Value held by a modifier.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ModValue {
    /// Numeric value.
    Number(f64),
    /// Boolean value (flags).
    Bool(bool),
    /// Text value.
    Text(String),
    /// Keyed table value (`PoB` list entries). The `"value"` key is scaled by tags.
    ListEntry(BTreeMap<String, ModValue>),
}

impl ModValue {
    /// Returns the number held, if this is a [`ModValue::Number`].
    #[must_use]
    pub const fn as_number(&self) -> Option<f64> {
        match self {
            Self::Number(n) => Some(*n),
            _ => None,
        }
    }

    /// Returns `false` only for `Bool(false)`, matching Lua truthiness (`0` is truthy).
    #[must_use]
    pub const fn is_truthy(&self) -> bool {
        !matches!(self, Self::Bool(false))
    }
}

impl From<f64> for ModValue {
    fn from(value: f64) -> Self {
        Self::Number(value)
    }
}

impl From<bool> for ModValue {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<&str> for ModValue {
    fn from(value: &str) -> Self {
        Self::Text(value.to_owned())
    }
}

/// One modifier: a named, typed value with flag requirements and evaluation tags.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mod {
    /// Stat name, for example `"Damage"`.
    pub name: String,
    /// Modifier kind.
    pub mod_type: ModType,
    /// Modifier value before tags apply.
    pub value: ModValue,
    /// Mod flags a query must contain.
    pub flags: ModFlags,
    /// Keyword flags a query must match.
    pub keyword_flags: KeywordFlags,
    /// Origin of the modifier, for example `"Item:Foo"`. Source filters compare the text
    /// before the first `:`.
    pub source: Option<String>,
    /// Tags that gate or scale the value, applied in order.
    pub tags: Vec<ModTag>,
}

impl Mod {
    /// Creates a number modifier of source `Base` that applies while the actor has `condition`.
    #[must_use]
    pub fn while_condition(name: &str, mod_type: ModType, value: f64, condition: &str) -> Self {
        Self::number(name, mod_type, value)
            .with_source("Base")
            .with_tag(ModTag::condition(condition))
    }

    /// Creates a modifier with no flags, source, or tags.
    #[must_use]
    pub fn new(name: &str, mod_type: ModType, value: ModValue) -> Self {
        Self {
            name: name.to_owned(),
            mod_type,
            value,
            flags: ModFlags::NONE,
            keyword_flags: KeywordFlags::NONE,
            source: None,
            tags: Vec::new(),
        }
    }

    /// Creates a numeric modifier.
    #[must_use]
    pub fn number(name: &str, mod_type: ModType, value: f64) -> Self {
        Self::new(name, mod_type, ModValue::Number(value))
    }

    /// Creates a `Flag` modifier with value `true`.
    #[must_use]
    pub fn flag(name: &str) -> Self {
        Self::new(name, ModType::Flag, ModValue::Bool(true))
    }

    /// Sets the required mod flags.
    #[must_use]
    pub const fn with_flags(mut self, flags: ModFlags) -> Self {
        self.flags = flags;
        self
    }

    /// Sets the required keyword flags.
    #[must_use]
    pub const fn with_keyword_flags(mut self, keyword_flags: KeywordFlags) -> Self {
        self.keyword_flags = keyword_flags;
        self
    }

    /// Sets the source.
    #[must_use]
    pub fn with_source(mut self, source: &str) -> Self {
        self.source = Some(source.to_owned());
        self
    }

    /// Appends a tag.
    #[must_use]
    pub fn with_tag(mut self, tag: ModTag) -> Self {
        self.tags.push(tag);
        self
    }

    /// Returns true when two modifiers target the same stat, type, flags, and tags
    /// (`modLib.compareModParams`).
    #[must_use]
    pub fn same_params(&self, other: &Self) -> bool {
        self.name == other.name
            && self.mod_type == other.mod_type
            && self.flags == other.flags
            && self.keyword_flags == other.keyword_flags
            && self.tags == other.tags
    }
}
