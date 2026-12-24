//! Interned names of tags and modifier families, and sets of tags.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// An interned tag of items or modifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TagId(pub(crate) u16);

/// An interned modifier family. An item cannot have two modifiers of one family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FamilyId(pub(crate) u16);

/// An interned tier group. Its modifiers differ only in their tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GroupId(pub(crate) u16);

/// Names in the order of their numbers.
#[derive(Debug, Clone, Default)]
pub(crate) struct Names {
    index: HashMap<String, u16>,
    names: Vec<String>,
}

impl Names {
    /// The number of `name`, which gets the next number when it is new.
    pub(crate) fn intern(&mut self, name: &str) -> Result<u16, String> {
        if let Some(&id) = self.index.get(name) {
            return Ok(id);
        }
        let id = u16::try_from(self.names.len())
            .map_err(|_| format!("too many names to number {name}"))?;
        self.index.insert(name.to_owned(), id);
        self.names.push(name.to_owned());
        Ok(id)
    }

    pub(crate) fn get(&self, name: &str) -> Option<u16> {
        self.index.get(name).copied()
    }

    pub(crate) fn name(&self, id: u16) -> &str {
        self.names.get(usize::from(id)).map_or("", String::as_str)
    }
}

/// A set of tags.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TagSet(Vec<u64>);

impl TagSet {
    /// Adds `tag`.
    pub fn insert(&mut self, TagId(tag): TagId) {
        let word = usize::from(tag / 64);
        if self.0.len() <= word {
            self.0.resize(word + 1, 0);
        }
        self.0[word] |= 1 << (tag % 64);
    }

    /// Whether the set has `tag`.
    #[must_use]
    pub fn contains(&self, TagId(tag): TagId) -> bool {
        self.0
            .get(usize::from(tag / 64))
            .is_some_and(|word| word & (1 << (tag % 64)) != 0)
    }
}

impl FromIterator<TagId> for TagSet {
    fn from_iter<I: IntoIterator<Item = TagId>>(tags: I) -> Self {
        let mut set = Self::default();
        for tag in tags {
            set.insert(tag);
        }
        set
    }
}
