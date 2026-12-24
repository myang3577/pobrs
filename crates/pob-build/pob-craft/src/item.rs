//! The item that the methods change, and its limits.

use pob_core::Game;
use pob_data_gen::game_data::BaseItemDef;
use serde::{Deserialize, Serialize};

use crate::Crafting;
use crate::pool::{AffixId, Slot, TagId, TagSet};

/// Rarity of an item that a method can change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rarity {
    /// No explicit modifiers.
    Normal,
    /// Up to one prefix and one suffix.
    Magic,
    /// Up to three prefixes and three suffixes for most bases.
    Rare,
}

/// An influence of a `PoE` 1 item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Influence {
    /// Shaper.
    Shaper,
    /// Elder.
    Elder,
    /// Crusader.
    Crusader,
    /// Redeemer.
    Redeemer,
    /// Hunter.
    Hunter,
    /// Warlord.
    Warlord,
}

impl Influence {
    /// Every influence, in client order.
    pub const ALL: [Self; 6] = [
        Self::Shaper,
        Self::Elder,
        Self::Crusader,
        Self::Redeemer,
        Self::Hunter,
        Self::Warlord,
    ];

    /// The name in item text.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Shaper => "Shaper",
            Self::Elder => "Elder",
            Self::Crusader => "Crusader",
            Self::Redeemer => "Redeemer",
            Self::Hunter => "Hunter",
            Self::Warlord => "Warlord",
        }
    }

    /// The key of the influence in `BaseItemDef::influence_tags`.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Shaper => "shaper",
            Self::Elder => "elder",
            Self::Crusader => "crusader",
            Self::Redeemer => "eyrie",
            Self::Hunter => "basilisk",
            Self::Warlord => "adjudicator",
        }
    }
}

/// How an explicit modifier came to the item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModKind {
    /// Rolled from a pool.
    Rolled,
    /// Added by a method that marks the modifier as crafted.
    Crafted,
    /// A revealed desecrated modifier.
    Desecrated,
}

/// An explicit modifier of an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemMod {
    /// A known modifier.
    Known {
        /// The modifier.
        affix: AffixId,
        /// Its side.
        slot: Slot,
        /// How it came to the item.
        kind: ModKind,
        /// Whether it is locked in place. No method removes it.
        fractured: bool,
    },
    /// A veiled or desecrated modifier that the player did not reveal yet.
    Unrevealed {
        /// Its side.
        slot: Slot,
    },
}

impl ItemMod {
    /// The side of the modifier.
    #[must_use]
    pub const fn slot(self) -> Slot {
        match self {
            Self::Known { slot, .. } | Self::Unrevealed { slot } => slot,
        }
    }

    /// The modifier, or `None` before it is revealed.
    #[must_use]
    pub const fn affix(self) -> Option<AffixId> {
        match self {
            Self::Known { affix, .. } => Some(affix),
            Self::Unrevealed { .. } => None,
        }
    }

    /// Whether the modifier is of `kind`.
    #[must_use]
    pub fn is(self, kind: ModKind) -> bool {
        matches!(self, Self::Known { kind: own, .. } if own == kind)
    }

    /// Whether the modifier is locked in place.
    #[must_use]
    pub const fn is_fractured(self) -> bool {
        matches!(
            self,
            Self::Known {
                fractured: true,
                ..
            }
        )
    }
}

/// An item without its values.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CraftItem {
    /// Position of the base in `GameDataBundle::bases`.
    pub base: u32,
    /// Item level.
    pub item_level: u16,
    /// Rarity.
    pub rarity: Rarity,
    /// Influences, sorted.
    pub influences: Vec<Influence>,
    /// Whether the item is corrupted.
    pub corrupted: bool,
    /// Spawn tags besides those of the base, such as the skill of a cluster jewel.
    pub extra_tags: Vec<TagId>,
    /// Prefixes and suffixes.
    pub mods: Vec<ItemMod>,
    /// Implicit modifiers that a method added.
    pub implicits: Vec<AffixId>,
}

impl CraftItem {
    /// A normal item without modifiers.
    #[must_use]
    pub const fn new(base: u32, item_level: u16) -> Self {
        Self {
            base,
            item_level,
            rarity: Rarity::Normal,
            influences: Vec::new(),
            corrupted: false,
            extra_tags: Vec::new(),
            mods: Vec::new(),
            implicits: Vec::new(),
        }
    }

    /// Adds an influence, once.
    pub fn add_influence(&mut self, influence: Influence) {
        if let Err(at) = self.influences.binary_search(&influence) {
            self.influences.insert(at, influence);
        }
    }

    /// Adds an implicit modifier, once.
    pub fn add_implicit(&mut self, affix: AffixId) {
        if !self.implicits.contains(&affix) {
            self.implicits.push(affix);
        }
    }

    /// The number of modifiers on a side.
    #[must_use]
    pub fn count(&self, slot: Slot) -> usize {
        self.mods
            .iter()
            .filter(|item_mod| item_mod.slot() == slot)
            .count()
    }

    /// The modifiers that are known.
    pub fn affixes(&self) -> impl Iterator<Item = AffixId> {
        self.mods.iter().filter_map(|item_mod| item_mod.affix())
    }
}

/// The most prefixes and suffixes of an item by its class, as `[prefixes, suffixes]`. The lines of
/// its base and modifiers can allow more or fewer.
#[must_use]
pub fn slot_limits(game: Game, base: &BaseItemDef, rarity: Rarity, corrupted: bool) -> [u8; 2] {
    match rarity {
        Rarity::Normal => [0, 0],
        Rarity::Magic => [1, 1],
        Rarity::Rare => match base.item_type.as_str() {
            "Jewel" => {
                let abyss = base.sub_type.as_deref() == Some("Abyss");
                if game == Game::Poe1 && corrupted && abyss {
                    [3, 3]
                } else {
                    [2, 2]
                }
            }
            "Graft" => [2, 2],
            "Flask" | "Charm" | "Tincture" | "Prospero's Coin" => [1, 1],
            _ => [3, 3],
        },
    }
}

/// How many more prefixes and suffixes the `lines` of a base or a modifier allow, such as
/// "+1 Suffix Modifier allowed".
pub(crate) fn allowed_slots<'l>(lines: impl IntoIterator<Item = &'l str>) -> [i8; 2] {
    let mut allowed = [0; 2];
    for line in lines {
        let words: Vec<&str> = line.split_whitespace().collect();
        let [number, side, "Modifier" | "Modifiers", "allowed"] = words[..] else {
            continue;
        };
        let slot = match side {
            "Prefix" => Slot::Prefix,
            "Suffix" => Slot::Suffix,
            _ => continue,
        };
        allowed[slot.index()] += number.parse::<i8>().unwrap_or(0);
    }
    allowed
}

impl Crafting {
    /// The slots of a side of `item`, with and without a modifier. Below 0 when its lines take more
    /// slots than its class has.
    ///
    /// Assumption: the numbers of "+1 Suffix Modifier allowed" lines apply to magic and to rare
    /// items. The client text does not name a rarity.
    fn signed_limit(&self, item: &CraftItem, slot: Slot) -> isize {
        let Some(base) = self.base(item.base) else {
            return 0;
        };
        if item.rarity == Rarity::Normal {
            return 0;
        }
        let at = slot.index();
        let limit = slot_limits(self.game, &base.def, item.rarity, item.corrupted)[at];
        let more = item.affixes().map(|id| self.affix(id).allowed_slots[at]);
        let more: isize = more.chain([base.allowed_slots[at]]).map(isize::from).sum();
        isize::from(limit) + more
    }

    /// The slots of a side of `item` without a modifier. Below 0 when the side has too many.
    pub(crate) fn room(&self, item: &CraftItem, slot: Slot) -> isize {
        let used = isize::try_from(item.count(slot)).unwrap_or(isize::MAX);
        self.signed_limit(item, slot) - used
    }

    /// The most modifiers that a side of `item` can have.
    #[must_use]
    pub fn slot_limit(&self, item: &CraftItem, slot: Slot) -> usize {
        usize::try_from(self.signed_limit(item, slot)).unwrap_or(0)
    }

    /// The number of modifiers that still fit on a side of `item`.
    #[must_use]
    pub fn open_slots(&self, item: &CraftItem, slot: Slot) -> usize {
        usize::try_from(self.room(item, slot)).unwrap_or(0)
    }

    /// Whether no modifier of `item` excludes `affix`.
    #[must_use]
    pub fn fits(&self, item: &CraftItem, affix: AffixId) -> bool {
        let affix = self.affix(affix);
        !item
            .affixes()
            .any(|other| self.affix(other).shares_family(affix))
    }

    /// The tags of `item` that spawn weights read.
    #[must_use]
    pub fn item_tags(&self, item: &CraftItem) -> TagSet {
        let mut tags = self
            .base(item.base)
            .map_or_default(|base| base.tags.clone());
        let influence = item.influences.iter().flat_map(|influence| {
            self.influence_tag_ids(item.base, *influence)
                .iter()
                .copied()
        });
        let added = item
            .affixes()
            .flat_map(|affix| self.affix(affix).adds_tags.iter().copied());
        for tag in influence
            .chain(item.extra_tags.iter().copied())
            .chain(added)
        {
            tags.insert(tag);
        }
        tags
    }

    /// The tags that the influences of `item` give it.
    pub(crate) fn influence_tag_set(&self, item: &CraftItem) -> TagSet {
        item.influences
            .iter()
            .flat_map(|influence| {
                self.influence_tag_ids(item.base, *influence)
                    .iter()
                    .copied()
            })
            .collect()
    }

    /// The tags of the modifiers of `item` that change later spawn weights, sorted.
    pub(crate) fn weight_tags(&self, item: &CraftItem) -> Vec<TagId> {
        let mut tags: Vec<TagId> = item
            .affixes()
            .flat_map(|affix| self.affix(affix).adds_tags.iter().copied())
            .filter(|&tag| self.is_weight_tag(tag))
            .collect();
        tags.sort_unstable();
        tags.dedup();
        tags
    }

    /// Whether `item` breaks no limit of sides, families, and rarity.
    #[must_use]
    pub fn is_valid(&self, item: &CraftItem) -> bool {
        let affixes: Vec<AffixId> = item.affixes().collect();
        let exclusive = affixes.iter().enumerate().all(|(at, first)| {
            affixes[at + 1..]
                .iter()
                .all(|second| !self.affix(*first).shares_family(self.affix(*second)))
        });
        exclusive
            && Slot::ALL
                .iter()
                .all(|slot| item.count(*slot) == 0 || self.room(item, *slot) >= 0)
    }
}
