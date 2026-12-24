//! The crafting methods of both games.

use std::fmt;

use pob_core::Game;
use pob_data_gen::crafting::ModLimits;
use serde::{Deserialize, Serialize};

use crate::item::{CraftItem, ModKind, Rarity};
use crate::step::{CountChances, Step};
use crate::{Crafting, poe1, poe2};

/// One way to change an item.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "game", content = "method")]
pub enum Method {
    /// A method of `PoE` 1.
    Poe1(poe1::Method),
    /// A method of `PoE` 2.
    Poe2(poe2::Method),
}

/// The methods of one game.
pub trait Rules: Sized {
    /// Every method for the class of `item`, with the reason when the item cannot take it now.
    #[must_use]
    fn list(crafting: &Crafting, item: &CraftItem) -> Vec<MethodInfo>;

    /// The steps of the method for `item` in its present state.
    ///
    /// # Errors
    ///
    /// Returns the reason when the item cannot take the method.
    fn steps(
        &self,
        crafting: &Crafting,
        item: &CraftItem,
        assumptions: &Assumptions,
    ) -> Result<Vec<Step>, NotUsable>;

    /// What one use of the method costs.
    #[must_use]
    fn cost(&self, crafting: &Crafting) -> Vec<Cost>;
}

/// A group of methods in the lists of the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MethodGroup {
    /// Orbs that change rarity and modifiers.
    Currency,
    /// Essences.
    Essence,
    /// Fossils in resonators.
    Fossil,
    /// Harvest crafts.
    Harvest,
    /// Crafting bench.
    Bench,
    /// Orbs that add or change influence modifiers.
    Influence,
    /// Searing Exarch and Eater of Worlds currency.
    Eldritch,
    /// Veiled and desecrated modifiers.
    Hidden,
    /// Liquid Emotions.
    Emotion,
    /// Methods that corrupt the item.
    Corruption,
}

/// A method as a list of the app shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct MethodInfo {
    /// The method.
    pub method: Method,
    /// Its group.
    pub group: MethodGroup,
    /// Name.
    pub name: String,
    /// Client description.
    pub description: String,
    /// `BaseItemTypes.Id` of the item whose art stands for the method. The bench and Harvest use
    /// their first cost.
    pub art: Option<String>,
    /// Why the item cannot take it.
    pub blocked: Option<NotUsable>,
}

/// An amount of an item that a method uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cost {
    /// `BaseItemTypes.Id`.
    pub base_id: String,
    /// Amount.
    pub count: u32,
}

/// Why an item cannot take a method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotUsable {
    /// The method needs another rarity.
    Rarity,
    /// The item is corrupted.
    Corrupted,
    /// No side has an open slot for it.
    NoOpenSlot,
    /// The item has no modifier that the method can change.
    NothingToChange,
    /// The item is of a class or base that does not take it.
    ItemClass,
    /// The item level does not fit.
    ItemLevel,
    /// No modifier of the pool fits.
    EmptyPool,
    /// The item has a modifier that excludes the new one.
    TakenFamily,
    /// The item has an influence.
    Influenced,
    /// The item has no influence that the method needs.
    NotInfluenced,
    /// The item has an eldritch implicit modifier.
    EldritchImplicit,
    /// The item has a fractured modifier.
    Fractured,
    /// The item has a modifier that is not revealed yet.
    Unrevealed,
    /// The item has no modifier to reveal.
    NothingToReveal,
    /// The item already has the most crafted or desecrated modifiers.
    TooManyCrafted,
    /// Neither the Searing Exarch nor the Eater of Worlds is dominant.
    NoDominant,
    /// Parts of the method exclude each other.
    Contradiction,
    /// The game client does not hold the chances of the method.
    UnknownChances,
    /// The data has no such method.
    Unknown,
}

impl fmt::Display for NotUsable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Rarity => "The item has the wrong rarity",
            Self::Corrupted => "The item is corrupted",
            Self::NoOpenSlot => "The item has no open slot for it",
            Self::NothingToChange => "The item has no modifier to change",
            Self::ItemClass => "This item class does not take it",
            Self::ItemLevel => "The item level does not fit",
            Self::EmptyPool => "No modifier can roll",
            Self::TakenFamily => "A modifier of the item excludes the new one",
            Self::Influenced => "The item is influenced",
            Self::NotInfluenced => "The item needs an influence",
            Self::EldritchImplicit => "The item has an eldritch implicit modifier",
            Self::Fractured => "The item has a fractured modifier",
            Self::Unrevealed => "The item has an unrevealed modifier",
            Self::NothingToReveal => "The item has no unrevealed modifier",
            Self::TooManyCrafted => "The item cannot have more modifiers of this kind",
            Self::NoDominant => "The item needs a dominant eldritch implicit",
            Self::Contradiction => "These parts exclude each other",
            Self::UnknownChances => "The game client does not hold the chances",
            Self::Unknown => "The data does not have it",
        })
    }
}

/// Rule numbers that the game client does not hold. The start values give each count that the
/// client allows the same chance.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assumptions {
    /// Modifier count of a new magic item.
    pub magic_mods: CountChances,
    /// Modifier count of a new rare item.
    pub rare_mods: CountChances,
}

impl Crafting {
    /// The assumptions with the same chance for each count that the client allows.
    #[must_use]
    pub fn equal_assumptions(&self) -> Assumptions {
        let equal = |limits: ModLimits| CountChances::equal(limits.min_mods, limits.max_mods);
        Assumptions {
            magic_mods: equal(self.data.rarities.magic),
            rare_mods: equal(self.data.rarities.rare),
        }
    }

    /// Whether the client holds only which modifiers can roll, not their weights.
    #[must_use]
    pub fn weights_are_estimates(&self) -> bool {
        self.game == Game::Poe2
    }

    /// Every method for the class of `item`, with the reason when the item cannot take it now.
    #[must_use]
    pub fn methods(&self, item: &CraftItem) -> Vec<MethodInfo> {
        match self.game {
            Game::Poe1 => poe1::Method::list(self, item),
            Game::Poe2 => poe2::Method::list(self, item),
        }
    }

    /// The steps of `method` for `item` in its present state.
    ///
    /// # Errors
    ///
    /// Returns the reason when the item cannot take the method.
    pub fn steps(
        &self,
        item: &CraftItem,
        method: &Method,
        assumptions: &Assumptions,
    ) -> Result<Vec<Step>, NotUsable> {
        match (self.game, method) {
            (Game::Poe1, Method::Poe1(method)) => method.steps(self, item, assumptions),
            (Game::Poe2, Method::Poe2(method)) => method.steps(self, item, assumptions),
            _ => Err(NotUsable::Unknown),
        }
    }

    /// Checks that `item` can have one more modifier of `kind`.
    ///
    /// # Errors
    ///
    /// Returns [`NotUsable::TooManyCrafted`] when it has the most that the game allows.
    pub fn check_kind(&self, item: &CraftItem, kind: ModKind) -> Result<(), NotUsable> {
        match (self.game, kind) {
            (Game::Poe1, ModKind::Crafted) => poe1::check_crafted(self, item),
            (Game::Poe2, ModKind::Crafted) => poe2::check_not_crafted(item),
            (Game::Poe2, ModKind::Desecrated) => poe2::check_not_desecrated(item),
            (Game::Poe1, ModKind::Desecrated) | (_, ModKind::Rolled) => Ok(()),
        }
    }

    /// What one use of `method` costs.
    #[must_use]
    pub fn cost(&self, method: &Method) -> Vec<Cost> {
        match method {
            Method::Poe1(method) => method.cost(self),
            Method::Poe2(method) => method.cost(self),
        }
    }
}

/// Checks that `item` has one of `rarities` and is not corrupted.
///
/// # Errors
///
/// Returns the reason when it does not.
pub fn check_open(item: &CraftItem, rarities: &[Rarity]) -> Result<(), NotUsable> {
    if item.corrupted {
        return Err(NotUsable::Corrupted);
    }
    if rarities.contains(&item.rarity) {
        Ok(())
    } else {
        Err(NotUsable::Rarity)
    }
}
