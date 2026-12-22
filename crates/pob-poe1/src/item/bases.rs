//! Item base data used by the parser.
//!
//! The parser works without a base table. Supplying bases enables magic item base matching,
//! requirements, and default sockets, as upstream does with `data.itemBases`. Build the table from
//! an exported game data bundle with [`ItemBases::from_bundle`].

use std::collections::{BTreeMap, BTreeSet, HashMap};

use pob_core::mod_scalability::ModScalability;
use pob_data_gen::game_data::{
    ArmorStats, BaseItemDef, CatalystDef, GameDataBundle, WeaponStats, WeaponTypeDef,
};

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
    /// True for armor, weapon, flask, and tincture bases. These get normalized quality.
    pub has_quality: bool,
    /// Implicit modifier text of the base. Lines are separated by `\n`.
    pub implicit: Option<String>,
    /// Weapon statistics.
    pub weapon: Option<WeaponStats>,
    /// Armor, evasion, energy shield, and ward statistics.
    pub armor: Option<ArmorStats>,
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
                || def.armor.is_some()
                || def.flask.is_some()
                || def.tincture.is_some(),
            implicit: def.implicit.clone(),
            weapon: def.weapon.clone(),
            armor: def.armor.clone(),
            buff_lines: def.flask.as_ref().map_or_else(Vec::new, |f| f.buff.clone()),
        }
    }
}

/// Lookup table of item bases by name, with the rules for the values of modifier lines.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ItemBases {
    bases: HashMap<String, ItemBase>,
    /// First byte and byte length of every base name. Limits the substrings that
    /// [`Self::find_in_name`] looks up.
    name_shapes: BTreeSet<(u8, usize)>,
    pub(super) mod_scalability: ModScalability,
    weapon_types: BTreeMap<String, WeaponTypeDef>,
    catalysts: Vec<CatalystDef>,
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
        let mut bases = Self {
            mod_scalability: bundle.mod_scalability.clone(),
            weapon_types: bundle.weapon_types.clone(),
            catalysts: bundle.catalysts.clone(),
            ..Self::new()
        };
        for def in &bundle.bases {
            bases.insert(ItemBase::from_base_def(def));
        }
        bases
    }

    /// Adds a base. A base with the same name is replaced.
    pub fn insert(&mut self, base: ItemBase) {
        if let Some(&first) = base.name.as_bytes().first() {
            self.name_shapes.insert((first, base.name.len()));
        }
        self.bases.insert(base.name.clone(), base);
    }

    /// Finds a base by exact name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&ItemBase> {
        self.bases.get(name)
    }

    /// The weapon type of an item type, or `None` when the item type is not a weapon type.
    #[must_use]
    pub fn weapon_type(&self, item_type: &str) -> Option<&WeaponTypeDef> {
        self.weapon_types.get(item_type)
    }

    /// The catalyst with the name of a `Catalyst:` line.
    #[must_use]
    pub fn catalyst_by_name(&self, name: &str) -> Option<&CatalystDef> {
        self.catalysts.iter().find(|catalyst| catalyst.name == name)
    }

    /// The catalyst whose quality line (for example `Quality (Attack Modifiers)`) is `line`.
    #[must_use]
    pub fn catalyst_by_quality_line(&self, line: &str) -> Option<&CatalystDef> {
        self.catalysts
            .iter()
            .find(|catalyst| catalyst.quality_line == line)
    }

    /// Returns true when the table has no bases.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.bases.is_empty()
    }

    /// Finds the longest base name inside `name`. Returns the base and its byte range. Equal
    /// lengths go to the lexicographically smallest base name, and a base that occurs more than
    /// once gives its first occurrence.
    #[must_use]
    pub fn find_in_name(&self, name: &str) -> Option<(&ItemBase, usize, usize)> {
        let mut best: Option<(&ItemBase, usize, usize)> = None;
        for (start, &first) in name.as_bytes().iter().enumerate() {
            let best_len = best.map_or(0, |(_, ps, pe)| pe - ps);
            let rest = name.len() - start;
            // Later starts leave even less text, so none can match the best length.
            if rest < best_len {
                break;
            }
            let lengths = self.name_shapes.range((first, best_len)..=(first, rest));
            for &(_, len) in lengths {
                let end = start + len;
                let Some(base) = name.get(start..end).and_then(|text| self.bases.get(text)) else {
                    continue;
                };
                let better = best.is_none_or(|(prev, ps, pe)| {
                    len > pe - ps || (len == pe - ps && base.name < prev.name)
                });
                if better {
                    best = Some((base, start, end));
                }
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::{ItemBase, ItemBases};

    fn find<'a>(bases: &[&str], name: &'a str) -> Option<(&'a str, usize)> {
        let mut table = ItemBases::new();
        for base in bases {
            table.insert(ItemBase {
                name: (*base).to_owned(),
                ..ItemBase::default()
            });
        }
        let (base, start, end) = table.find_in_name(name)?;
        assert_eq!(base.name, name[start..end]);
        Some((&name[start..end], start))
    }

    #[test]
    fn longest_base_wins() {
        let bases = ["Flask", "Life Flask", "Divine Life Flask"];
        assert_eq!(
            find(&bases, "Seething Divine Life Flask of Heat"),
            Some(("Divine Life Flask", 9))
        );
    }

    #[test]
    fn equal_lengths_go_to_the_smallest_name() {
        assert_eq!(find(&["Ruby", "Onyx"], "Ruby Onyx"), Some(("Onyx", 5)));
        assert_eq!(find(&["Ruby", "Onyx"], "Onyx Ruby"), Some(("Onyx", 0)));
        assert_eq!(find(&["abcd", "bcde"], "xbcde abcd"), Some(("abcd", 6)));
    }

    #[test]
    fn repeated_base_gives_the_first_occurrence() {
        assert_eq!(find(&["Ring"], "a Ring of Ring"), Some(("Ring", 2)));
    }

    #[test]
    fn matches_inside_words_and_next_to_multibyte_text() {
        assert_eq!(find(&["Ring"], "MaelströmRinger"), Some(("Ring", 10)));
        assert_eq!(find(&["Ruby Ring"], "Ruby"), None);
        assert_eq!(find(&[], "Ring"), None);
    }
}
