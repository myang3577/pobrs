//! The modifiers of the game data bundle in the form that the pools read.

use pob_data_gen::crafting::CraftMod;
use pob_data_gen::game_data::{AffixSource, AffixType, ItemAffixDef};
use serde::{Deserialize, Serialize};

use crate::item::allowed_slots;

use super::tags::{FamilyId, GroupId, Names, TagId};

/// The side of an explicit modifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Slot {
    /// Prefix.
    Prefix,
    /// Suffix.
    Suffix,
}

impl Slot {
    /// Both sides, prefixes first.
    pub const ALL: [Self; 2] = [Self::Prefix, Self::Suffix];

    /// The other side.
    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::Prefix => Self::Suffix,
            Self::Suffix => Self::Prefix,
        }
    }

    pub(crate) const fn index(self) -> usize {
        match self {
            Self::Prefix => 0,
            Self::Suffix => 1,
        }
    }
}

/// The position of a modifier in `GameDataBundle::item_affixes`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct AffixId(pub u32);

impl AffixId {
    /// The position as an index.
    #[must_use]
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

/// One modifier with interned tags.
#[derive(Debug, Clone)]
pub struct Affix {
    /// `ItemAffixDef::id`.
    pub id: String,
    /// Upstream table of the modifier.
    pub source: AffixSource,
    /// Prefix, suffix, or the implicit kinds.
    pub kind: AffixType,
    /// Required item level.
    pub level: u16,
    /// Tier group: the modifiers that differ only in their tier.
    pub group: GroupId,
    /// Mutual-exclusion families.
    pub families: Vec<FamilyId>,
    /// Tags that say what the modifier does.
    pub mod_tags: Vec<TagId>,
    /// Tags that the modifier gives its item.
    pub adds_tags: Vec<TagId>,
    /// Item types and base names that can have the modifier. Empty when only the weights say it.
    pub allowed_types: Vec<String>,
    pub(crate) weights: Vec<(TagId, u32)>,
    pub(crate) multipliers: Vec<(TagId, u32)>,
    /// Whether only an upgrade gives the modifier. Its client weight is 0.
    pub elevated: bool,
    /// More prefixes and suffixes that the modifier allows on its item.
    pub(crate) allowed_slots: [i8; 2],
}

impl Affix {
    /// The side of an explicit modifier, or `None` for an implicit one.
    #[must_use]
    pub const fn slot(&self) -> Option<Slot> {
        match self.kind {
            AffixType::Prefix => Some(Slot::Prefix),
            AffixType::Suffix => Some(Slot::Suffix),
            _ => None,
        }
    }

    /// Whether the modifier has `tag`.
    #[must_use]
    pub fn has_tag(&self, tag: TagId) -> bool {
        self.mod_tags.contains(&tag)
    }

    /// Whether the modifiers exclude each other.
    #[must_use]
    pub fn shares_family(&self, other: &Self) -> bool {
        self.families
            .iter()
            .any(|family| other.families.contains(family))
    }

    pub(crate) fn compile(
        def: &ItemAffixDef,
        facts: &CraftMod,
        tags: &mut Names,
        families: &mut Names,
        groups: &mut Names,
    ) -> Result<Self, String> {
        let mut intern_all = |names: &[String]| {
            names
                .iter()
                .map(|name| tags.intern(name).map(TagId))
                .collect::<Result<Vec<_>, _>>()
        };
        let weight_keys = intern_all(&def.weight_keys)?;
        let multiplier_keys = intern_all(&def.weight_multiplier_keys)?;
        Ok(Self {
            id: def.id.clone(),
            source: def.source,
            kind: def.affix_type,
            level: def.level,
            group: GroupId(groups.intern(&def.group)?),
            families: facts
                .families
                .iter()
                .map(|name| families.intern(name).map(FamilyId))
                .collect::<Result<_, _>>()?,
            mod_tags: intern_all(&def.mod_tags)?,
            adds_tags: intern_all(&facts.adds_tags)?,
            weights: weight_keys
                .into_iter()
                .zip(def.weight_vals.iter().copied())
                .collect(),
            multipliers: multiplier_keys
                .into_iter()
                .zip(def.weight_multiplier_vals.iter().copied())
                .collect(),
            allowed_types: def.allowed_types.clone(),
            elevated: def.affix_name.contains("Elevated"),
            allowed_slots: allowed_slots(def.lines.iter().map(String::as_str)),
        })
    }
}
