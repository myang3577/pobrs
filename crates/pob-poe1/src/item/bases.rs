//! Item base data used by the parser.
//!
//! The parser works without a base table. Supplying bases enables magic item base matching,
//! requirements, and default sockets, as upstream does with `data.itemBases`. Build the table from
//! an exported game data bundle with [`ItemBases::from_bundle`].

use std::collections::HashMap;

use pob_data_gen::game_data::{ArmourStats, BaseItemDef, GameDataBundle, WeaponStats};

/// The parts of an item base that the parser reads.
#[derive(Debug, Clone, Default, PartialEq)]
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
    /// Implicit modifier text of the base. Lines are separated by `\n`.
    pub implicit: Option<String>,
    /// Weapon statistics.
    pub weapon: Option<WeaponStats>,
    /// Armour, evasion, energy shield, and ward statistics.
    pub armour: Option<ArmourStats>,
    /// Buff lines of a flask base (`flask.buff`).
    pub buff_lines: Vec<String>,
}

impl ItemBase {
    /// Converts an exported base definition (`data.itemBases` entry).
    #[must_use]
    pub fn from_base_def(def: &BaseItemDef) -> Self {
        Self {
            name: def.name.clone(),
            item_type: def.item_type.clone(),
            sub_type: def.sub_type.clone(),
            req_str: def.req_str,
            req_dex: def.req_dex,
            req_int: def.req_int,
            req_level: def.req_level,
            socket_limit: def.socket_limit,
            // Same condition as `Item:NormaliseQuality`.
            has_quality: def.weapon.is_some()
                || def.armour.is_some()
                || def.flask.is_some()
                || def.tincture.is_some(),
            implicit: def.implicit.clone(),
            weapon: def.weapon.clone(),
            armour: def.armour.clone(),
            buff_lines: def.flask.as_ref().map_or_else(Vec::new, |f| f.buff.clone()),
        }
    }
}

/// Lookup table of item bases by name.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ItemBases {
    bases: HashMap<String, ItemBase>,
}

impl ItemBases {
    /// Creates an empty table.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds the table from every base of a game data bundle. Hidden bases stay in, as upstream
    /// `data.itemBases` keeps them.
    #[must_use]
    pub fn from_bundle(bundle: &GameDataBundle) -> Self {
        let mut bases = Self::new();
        for def in &bundle.bases {
            bases.insert(ItemBase::from_base_def(def));
        }
        bases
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
