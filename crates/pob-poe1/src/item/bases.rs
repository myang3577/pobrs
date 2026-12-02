//! Item base data used by the parser.
//!
//! The full base table is generated data and is not part of this crate yet. The parser works
//! without it. Supplying bases enables magic item base matching, requirements, and default
//! sockets, as upstream does with `data.itemBases`.

use std::collections::HashMap;

/// The parts of an item base that the parser reads.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ItemBase {
    /// Base name, for example `Plate Vest`.
    pub name: String,
    /// Item type, for example `Body Armour` or `Jewel`.
    pub item_type: String,
    /// Optional sub type, for example `Talisman`.
    pub sub_type: Option<String>,
    /// Required strength.
    pub req_str: u32,
    /// Required dexterity.
    pub req_dex: u32,
    /// Required intelligence.
    pub req_int: u32,
    /// Required level.
    pub req_level: u32,
    /// Maximum socket count when the base has sockets.
    pub socket_limit: Option<u32>,
    /// True for armour, weapon, flask, and tincture bases. These get normalised quality.
    pub has_quality: bool,
}

/// Lookup table of item bases by name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ItemBases {
    bases: HashMap<String, ItemBase>,
}

impl ItemBases {
    /// Creates an empty table.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a base. A base with the same name is replaced.
    pub fn insert(&mut self, base: ItemBase) {
        self.bases.insert(base.name.clone(), base);
    }

    /// Finds a base by exact name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&ItemBase> {
        self.bases.get(name)
    }

    /// Returns true when the table has no bases.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.bases.is_empty()
    }

    /// Finds the longest base name inside `name`. Returns the base and its byte range.
    #[must_use]
    pub fn find_in_name(&self, name: &str) -> Option<(&ItemBase, usize, usize)> {
        let mut best: Option<(&ItemBase, usize, usize)> = None;
        for base in self.bases.values() {
            let Some(start) = name.find(base.name.as_str()) else {
                continue;
            };
            let end = start + base.name.len();
            let longer = best.is_none_or(|(prev, ps, pe)| {
                end - start > pe - ps || (end - start == pe - ps && base.name < prev.name)
            });
            if longer {
                best = Some((base, start, end));
            }
        }
        best
    }
}
