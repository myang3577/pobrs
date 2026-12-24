//! Edits of the item that no method does.

use pob_core::Game;
use pob_craft::item::{CraftItem, Influence, ItemMod, ModKind, Rarity};
use pob_craft::method::NotUsable;
use pob_craft::pool::AffixId;
use pob_data_gen::game_data::{AffixSource, AffixType};

use super::state::{State, random_rolls};
use super::{Action, BenchError, CraftingBench};
use crate::crafting::CraftingGame;

/// The most influences of an item.
const MAX_INFLUENCES: usize = 2;
/// The highest item level.
const MAX_ITEM_LEVEL: u16 = 100;

/// What an edit changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Edit {
    Base,
    ItemLevel,
    Rarity,
    Influence,
    Modifier,
    Fractured,
    /// The value of the modifier at this position.
    Roll(usize),
}

impl Edit {
    pub(super) const fn text(self) -> &'static str {
        match self {
            Self::Base => "Set base",
            Self::ItemLevel => "Set item level",
            Self::Rarity => "Set rarity",
            Self::Influence => "Set influence",
            Self::Modifier => "Set modifier",
            Self::Fractured => "Set fractured modifier",
            Self::Roll(_) => "Set value",
        }
    }
}

/// How a modifier of the table `source` counts on an item.
const fn kind_of(source: AffixSource) -> ModKind {
    match source {
        AffixSource::Master => ModKind::Crafted,
        AffixSource::Desecrated => ModKind::Desecrated,
        _ => ModKind::Rolled,
    }
}

/// Whether `item` has an eldritch implicit modifier. Such an item cannot get an influence.
fn is_eldritch(game: &CraftingGame, item: &CraftItem) -> bool {
    item.implicits.iter().any(|&affix| {
        let kind = game.engine().affix(affix).kind;
        matches!(kind, AffixType::Exarch | AffixType::Eater)
    })
}

/// Raises the rarity of `item` until its modifiers fit.
fn raise_rarity(game: &CraftingGame, item: &mut CraftItem) -> Result<(), NotUsable> {
    for rarity in [Rarity::Normal, Rarity::Magic, Rarity::Rare] {
        if rarity >= item.rarity {
            item.rarity = rarity;
            if game.engine().is_valid(item) {
                return Ok(());
            }
        }
    }
    Err(NotUsable::NoOpenSlot)
}

/// Puts `affix` at the position `at` of the modifiers of `item`.
fn insert_mod(
    game: &CraftingGame,
    item: &mut CraftItem,
    at: usize,
    affix: AffixId,
) -> Result<(), NotUsable> {
    let def = game.engine().affix(affix);
    let slot = def.slot().ok_or(NotUsable::NoOpenSlot)?;
    if def.level > item.item_level {
        return Err(NotUsable::ItemLevel);
    }
    let kind = kind_of(def.source);
    game.engine().check_kind(item, kind)?;
    if !game.engine().fits(item, affix) {
        return Err(NotUsable::TakenFamily);
    }
    let item_mod = ItemMod::Known {
        affix,
        slot,
        kind,
        fractured: false,
    };
    item.mods.insert(at, item_mod);
    raise_rarity(game, item)
}

impl CraftingBench {
    /// Starts with a normal item of the base at `base`, with the same item level.
    ///
    /// # Errors
    ///
    /// Returns an error when the data has no such base.
    pub fn set_base(&mut self, base: u32) -> Result<(), BenchError> {
        let state = Self::base_state(&self.game, base, self.item().item_level)?;
        self.edit(Edit::Base, |_, own| {
            *own = state;
            Ok(())
        })
    }

    /// Sets the item level, from 1 to 100.
    ///
    /// # Errors
    ///
    /// Returns an error while the player must choose a modifier.
    pub fn set_item_level(&mut self, level: u16) -> Result<(), BenchError> {
        self.edit(Edit::ItemLevel, |_, state| {
            state.item.item_level = level.clamp(1, MAX_ITEM_LEVEL);
            Ok(())
        })
    }

    /// Sets the rarity. The modifiers stay.
    ///
    /// # Errors
    ///
    /// Returns an error when the item has too many modifiers for it.
    pub fn set_rarity(&mut self, rarity: Rarity) -> Result<(), BenchError> {
        self.edit(Edit::Rarity, |game, state| {
            state.item.rarity = rarity;
            let fits = game.engine().is_valid(&state.item);
            fits.then_some(()).ok_or(NotUsable::Rarity.into())
        })
    }

    /// Whether [`Self::toggle_influence`] works for `influence`.
    #[must_use]
    pub fn takes_influence(&self, influence: Influence) -> bool {
        let engine = self.game.engine();
        let own = &self.item().influences;
        engine.game() == Game::Poe1
            && !engine
                .influence_tag_ids(self.item().base, influence)
                .is_empty()
            && (own.contains(&influence)
                || (own.len() < MAX_INFLUENCES && !is_eldritch(&self.game, self.item())))
    }

    /// Adds or removes an influence of a `PoE` 1 item. The modifiers that need a removed influence
    /// leave the item with it.
    ///
    /// # Errors
    ///
    /// Returns the reason when the item cannot have it.
    pub fn toggle_influence(&mut self, influence: Influence) -> Result<(), BenchError> {
        if !self.takes_influence(influence) {
            let eldritch = is_eldritch(&self.game, self.item());
            return Err(if eldritch {
                NotUsable::EldritchImplicit.into()
            } else {
                NotUsable::Influenced.into()
            });
        }
        self.edit(Edit::Influence, |game, state| {
            if state.item.influences.contains(&influence) {
                state.remove_influence(game, influence);
            } else {
                state.item.add_influence(influence);
            }
            Ok(())
        })
    }

    /// Puts `affix` in place of the modifier at `at`, or adds it when `at` is `None`. The rarity
    /// rises when the item needs it, and the values are random.
    ///
    /// # Errors
    ///
    /// Returns the reason when the modifier does not fit.
    pub fn set_mod(&mut self, at: Option<usize>, affix: AffixId) -> Result<(), BenchError> {
        self.check_no_choice()?;
        self.act(|game, state, sampler| {
            if let Some(at) = at {
                state.remove(at)?;
            }
            let at = at.unwrap_or(state.item.mods.len());
            insert_mod(game, &mut state.item, at, affix)?;
            state.rolls.insert(at, random_rolls(game, affix, sampler));
            Ok(Action::Edit(Edit::Modifier))
        })
    }

    /// Why [`Self::set_mod`] cannot add `affix` to the item, or `None` when it can.
    #[must_use]
    pub fn add_mod_blocked(&self, affix: AffixId) -> Option<NotUsable> {
        let mut item = self.item().clone();
        let at = item.mods.len();
        insert_mod(&self.game, &mut item, at, affix).err()
    }

    /// Removes the modifier at `at`. The rarity stays.
    ///
    /// # Errors
    ///
    /// Returns an error when the item has no such modifier.
    pub fn remove_mod(&mut self, at: usize) -> Result<(), BenchError> {
        self.edit(Edit::Modifier, |_, state| state.remove(at))
    }

    /// Locks the modifier at `at`, or makes it a normal one again.
    ///
    /// # Errors
    ///
    /// Returns an error when the item has no such modifier.
    pub fn set_fractured(&mut self, at: usize, fractured: bool) -> Result<(), BenchError> {
        self.edit(Edit::Fractured, |_, state| {
            let Some(ItemMod::Known { fractured: own, .. }) = state.item.mods.get_mut(at) else {
                return Err(BenchError::NoModifier);
            };
            *own = fractured;
            Ok(())
        })
    }

    /// Sets the value `value` of the modifier at `at` to `roll`, from 0 (lowest) to 1. Changes of
    /// one modifier in a row are one row of the history, so a slider can call it for each move.
    ///
    /// # Errors
    ///
    /// Returns an error when the item has no such value.
    pub fn set_roll(&mut self, at: usize, value: usize, roll: f64) -> Result<(), BenchError> {
        let joins = |row: &super::Row| row.action == Action::Edit(Edit::Roll(at));
        let last = self
            .done
            .checked_sub(1)
            .and_then(|last| self.rows.get(last));
        let same = last.is_some_and(joins);
        let before = self.done;
        self.edit(Edit::Roll(at), |_, state| {
            let own = state
                .rolls
                .get_mut(at)
                .and_then(|rolls| rolls.get_mut(value));
            *own.ok_or(BenchError::NoModifier)? = roll.clamp(0.0, 1.0);
            Ok(())
        })?;
        // An edit without a change adds no row.
        if same && self.done > before {
            self.rows.remove(self.done - 2);
            self.done -= 1;
        }
        Ok(())
    }

    fn edit(
        &mut self,
        kind: Edit,
        edit: impl FnOnce(&CraftingGame, &mut State) -> Result<(), BenchError>,
    ) -> Result<(), BenchError> {
        self.check_no_choice()?;
        let mut state = self.state().clone();
        edit(&self.game, &mut state)?;
        if state != *self.state() {
            self.push(Action::Edit(kind), state);
        }
        Ok(())
    }
}

impl State {
    /// Removes `influence` and the modifiers whose spawn weights name it.
    fn remove_influence(&mut self, game: &CraftingGame, influence: Influence) {
        let engine = game.engine();
        let tags = engine.influence_tag_ids(self.item.base, influence).iter();
        let tags: Vec<&str> = tags.map(|&tag| engine.tag_name(tag)).collect();
        let needs = |affix| {
            let keys = &game.affix_def(affix).weight_keys;
            keys.iter().any(|key| tags.contains(&key.as_str()))
        };
        self.item.influences.retain(|other| *other != influence);
        let before = self.item.mods.clone();
        self.item
            .mods
            .retain(|item_mod| !item_mod.affix().is_some_and(needs));
        self.keep_rolls(&before, |_| Vec::new());
    }

    fn remove(&mut self, at: usize) -> Result<(), BenchError> {
        if at >= self.item.mods.len() {
            return Err(BenchError::NoModifier);
        }
        self.item.mods.remove(at);
        self.rolls.remove(at);
        Ok(())
    }
}
