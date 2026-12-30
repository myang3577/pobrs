//! The filters of the lists of the database.

use std::borrow::Cow;
use std::collections::BTreeMap;

use super::DatabaseEntry;

/// The attribute of a gem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Attribute {
    /// Strength, a red gem.
    Strength,
    /// Dexterity, a green gem.
    Dexterity,
    /// Intelligence, a blue gem.
    Intelligence,
}

impl Attribute {
    /// The attribute of a gem with the color `color`: `str`, `dex`, or `int`.
    pub(super) fn of_color(color: &str) -> Option<Self> {
        match color {
            "str" => Some(Self::Strength),
            "dex" => Some(Self::Dexterity),
            "int" => Some(Self::Intelligence),
            _ => None,
        }
    }

    /// The name of the attribute.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Strength => "Strength",
            Self::Dexterity => "Dexterity",
            Self::Intelligence => "Intelligence",
        }
    }
}

/// A filter of the list of a category.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EntryFilter {
    /// The type of the entry inside its category, for example the item type.
    Kind(String),
    /// The attribute of a gem.
    Attribute(Attribute),
    /// A tag of a gem, for example `Fire`.
    Tag(String),
    /// The class whose ascendancies have the passive.
    Class(String),
    /// The ascendancy that has the passive.
    Ascendancy(String),
    /// The league that added the unique item.
    League(String),
    /// The tier of the uncut gem that makes the gem (`PoE` 2).
    GemTier {
        /// Whether the gem is a support gem, whose tiers are not those of the skill gems.
        is_support: bool,
        /// The tier.
        tier: u32,
    },
    /// The tree of the Atlas that has the passive, for example `Breach`.
    Tree(String),
}

impl EntryFilter {
    /// The name of the choice.
    #[must_use]
    pub fn label(&self) -> Cow<'_, str> {
        match self {
            Self::Kind(label)
            | Self::Tag(label)
            | Self::Class(label)
            | Self::Ascendancy(label)
            | Self::League(label)
            | Self::Tree(label) => label.into(),
            Self::Attribute(attribute) => attribute.label().into(),
            Self::GemTier { tier, .. } => format!("Tier {tier}").into(),
        }
    }

    /// The name of the filters of the same sort.
    #[must_use]
    pub const fn heading(&self) -> &'static str {
        match self {
            Self::Kind(_) => "Type",
            Self::Attribute(_) => "Attribute",
            Self::Tag(_) => "Tag",
            Self::Class(_) => "Class",
            Self::Ascendancy(_) => "Ascendancy",
            Self::League(_) => "League",
            Self::GemTier {
                is_support: false, ..
            } => "Skill gem tier",
            Self::GemTier {
                is_support: true, ..
            } => "Support gem tier",
            Self::Tree(_) => "Tree",
        }
    }
}

/// The filters that `entries` pass, each with the positions of its entries. The filters of one
/// sort are next to each other, by name.
#[must_use]
pub fn filters(entries: &[DatabaseEntry]) -> BTreeMap<EntryFilter, Vec<usize>> {
    let mut filters: BTreeMap<EntryFilter, Vec<usize>> = BTreeMap::new();
    for (index, entry) in entries.iter().enumerate() {
        for filter in &entry.filters {
            filters.entry(filter.clone()).or_default().push(index);
        }
    }
    filters
}
