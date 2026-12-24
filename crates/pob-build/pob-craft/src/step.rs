//! The game-neutral steps that every method compiles to. The sampler and the exact odds read the
//! same steps.

use crate::Crafting;
use crate::item::{CraftItem, Influence, ItemMod, ModKind, Rarity};
use crate::pool::{AffixId, PoolRule, Slot, TagId};

/// One change of an item.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// Sets the rarity.
    SetRarity(Rarity),
    /// Adds an influence.
    AddInfluence(Influence),
    /// Corrupts the item.
    Corrupt,
    /// Removes every modifier that matches.
    Clear(ModFilter),
    /// Removes modifiers that match, each with the same chance.
    Remove {
        /// How many.
        count: u8,
        /// Which ones.
        filter: ModFilter,
        /// Only those with the lowest level.
        lowest_level: bool,
    },
    /// Adds one of the modifiers that still fit, in proportion to their weights.
    AddOneOf {
        /// Modifiers and weights.
        affixes: Vec<(AffixId, u32)>,
        /// How the modifier counts.
        kind: ModKind,
        /// Whether the modifier is locked in place.
        fractured: bool,
    },
    /// Adds modifiers of a pool, one after the other. It stops when no modifier fits.
    Roll {
        /// How many.
        count: RollCount,
        /// The pool.
        rule: PoolRule,
    },
    /// Adds modifiers that the player reveals later, on open sides. Two open sides have the same
    /// chance. It stops when no side is open.
    AddUnrevealed {
        /// How many.
        count: RollCount,
        /// Only this side.
        slot: Option<Slot>,
    },
    /// Shows different modifiers of the pool in place of an unrevealed one, and keeps one of them.
    Reveal {
        /// How many modifiers the player can choose from.
        options: u8,
        /// One option has one of these modifier tags, if not empty.
        guaranteed: Vec<TagId>,
        /// How often the player can replace the options with new ones.
        rerolls: u8,
        /// The pool.
        rule: PoolRule,
        /// How the modifier counts.
        kind: ModKind,
    },
    /// Locks one modifier in place. Each one that matches has the same chance.
    Fracture(ModFilter),
    /// Changes one modifier of the item into its partner. Each pair whose first modifier is on the
    /// item and whose second one fits has the same chance.
    ReplaceOneOf(Vec<(AffixId, AffixId)>),
    /// Removes the implicit modifiers `removes`, and adds one of `affixes` by weight.
    SetImplicit {
        /// Implicit modifiers that it replaces.
        removes: Vec<AffixId>,
        /// Modifiers and weights.
        affixes: Vec<(AffixId, u32)>,
    },
    /// Does the steps with a chance in percent.
    Chance {
        /// Percent.
        percent: u8,
        /// The steps.
        steps: Vec<Self>,
    },
}

impl Step {
    /// Does a step whose result is not random. It does nothing for the other steps.
    pub(crate) fn apply_certain(&self, crafting: &Crafting, item: &mut CraftItem) {
        match self {
            Self::SetRarity(rarity) => item.rarity = *rarity,
            Self::AddInfluence(influence) => item.add_influence(*influence),
            Self::Corrupt => item.corrupted = true,
            Self::Clear(filter) => {
                item.mods
                    .retain(|item_mod| !filter.matches(crafting, *item_mod));
            }
            _ => {}
        }
    }
}

/// How many modifiers a roll adds.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RollCount {
    /// This many.
    Add(u8),
    /// Until the item has a total that these chances give.
    Total(CountChances),
}

/// Relative chances of modifier counts.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct CountChances(pub Vec<(u8, u32)>);

impl CountChances {
    /// The same chance for each count from `min` to `max`.
    #[must_use]
    pub fn equal(min: u8, max: u8) -> Self {
        Self((min..=max).map(|count| (count, 1)).collect())
    }

    /// Always `count`.
    #[must_use]
    pub fn exactly(count: u8) -> Self {
        Self(vec![(count, 1)])
    }
}

/// Which modifiers a step can remove or lock. It never matches a fractured modifier.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct ModFilter {
    /// Only this side.
    pub slot: Option<Slot>,
    /// Only this kind.
    pub kind: Option<ModKind>,
    /// Not this kind.
    pub without_kind: Option<ModKind>,
    /// Only modifiers with this tag.
    pub tag: Option<TagId>,
    /// Only modifiers that are known.
    pub known: bool,
    /// Only these modifiers, if not empty.
    pub among: Vec<AffixId>,
}

impl ModFilter {
    /// Matches the modifiers of one side.
    #[must_use]
    pub fn side(slot: Slot) -> Self {
        Self {
            slot: Some(slot),
            ..Self::default()
        }
    }

    /// Matches the modifiers of one kind.
    #[must_use]
    pub fn of_kind(kind: ModKind) -> Self {
        Self {
            kind: Some(kind),
            ..Self::default()
        }
    }

    /// Whether the filter matches `item_mod`.
    #[must_use]
    pub fn matches(&self, crafting: &Crafting, item_mod: ItemMod) -> bool {
        !item_mod.is_fractured()
            && self.slot.is_none_or(|slot| item_mod.slot() == slot)
            && self.kind.is_none_or(|kind| item_mod.is(kind))
            && self.without_kind.is_none_or(|kind| !item_mod.is(kind))
            && (!self.known || item_mod.affix().is_some())
            && (self.among.is_empty()
                || item_mod
                    .affix()
                    .is_some_and(|affix| self.among.contains(&affix)))
            && self.tag.is_none_or(|tag| {
                item_mod
                    .affix()
                    .is_some_and(|affix| crafting.affix(affix).has_tag(tag))
            })
    }

    /// The positions of the modifiers of `item` that match.
    #[must_use]
    pub fn positions(&self, crafting: &Crafting, item: &CraftItem) -> Vec<usize> {
        (0..item.mods.len())
            .filter(|&at| self.matches(crafting, item.mods[at]))
            .collect()
    }
}
