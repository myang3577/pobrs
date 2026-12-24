//! Items from a build or the base list to the bench, and back to the build.

use std::sync::{Arc, Mutex, PoisonError};

use pob_build::{BuildError, BuildState, CraftedItem, read_crafted_item, write_crafted_item};
use pob_craft::item::CraftItem;
use pob_craft::method::NotUsable;
use pob_craft::pool::Slot;

use super::state::State;
use super::{BenchError, CraftingBench};
use crate::crafting::CraftingGame;
use crate::views::items::crafting::craft_item::{CraftRarity, crafted_item_text};
use crate::{BuildSession, BuildView, SessionError};

/// The build item that the bench item came from.
#[derive(Debug, Clone)]
pub(super) struct Origin {
    /// The open build ([`BuildState::open_build_id`]).
    build: u64,
    item_id: u32,
    /// The text of the build item at the take and after each replacement. Another text means that
    /// the user changed the item, or that a new item has its ID. An undo in the build can bring
    /// back each of them. The copies of a bench share the texts, because a page sends a copy.
    texts: Arc<Mutex<Vec<String>>>,
}

impl Origin {
    /// Puts `text` in place of the item, which must be as the bench last saw it.
    fn replace(&self, state: &mut BuildState, text: &str) -> Result<(), BuildError> {
        if state.open_build_id() != self.build {
            return Err(BuildError::InvalidInput(
                "the item came from another build".to_owned(),
            ));
        }
        let mut texts = self.texts.lock().unwrap_or_else(PoisonError::into_inner);
        let current = build_item_text(state, self.item_id)?;
        if !texts.iter().any(|known| known == current) {
            return Err(BuildError::InvalidInput(
                "the item in the build changed after you took it".to_owned(),
            ));
        }
        state.set_item_text(self.item_id, text)?;
        let stored = build_item_text(state, self.item_id)?;
        if !texts.iter().any(|known| known == stored) {
            texts.push(stored.to_owned());
        }
        drop(texts);
        Ok(())
    }
}

impl CraftingBench {
    /// A bench with a normal item of the base at `base` ([`CraftingGame::bases`]). `seed` picks the
    /// random results.
    ///
    /// # Errors
    ///
    /// Returns an error when the data has no such base.
    pub fn from_base(
        game: Arc<CraftingGame>,
        base: u32,
        item_level: u16,
        seed: u64,
    ) -> Result<Self, BenchError> {
        let first = Self::base_state(&game, base, item_level)?;
        Ok(Self::new(game, first, seed))
    }

    /// A bench with the item `text`. Its quality, sockets, and unknown lines stay.
    ///
    /// # Errors
    ///
    /// Returns an error when the item is unique or its base is unknown.
    pub fn from_text(game: Arc<CraftingGame>, text: &str, seed: u64) -> Result<Self, BenchError> {
        let read = read_crafted_item(game.engine(), game.game_data(), text)?;
        Ok(Self::new(game, State::new(read, text.to_owned()), seed))
    }

    fn new(game: Arc<CraftingGame>, first: State, seed: u64) -> Self {
        Self {
            assumptions: game.engine().equal_assumptions(),
            game,
            first,
            rows: Vec::new(),
            done: 0,
            seed,
            origin: None,
        }
    }

    pub(super) fn base_state(
        game: &CraftingGame,
        base: u32,
        item_level: u16,
    ) -> Result<State, BenchError> {
        let option = game.base_option(base).ok_or(NotUsable::Unknown)?;
        let text = crafted_item_text(game.game(), &option, CraftRarity::Normal, "");
        let mut read = read_crafted_item(game.engine(), game.game_data(), &text)?;
        read.item.item_level = item_level;
        Ok(State::new(read, text))
    }

    /// The modifier lines of the item that the engine does not know. They stay on the item, but
    /// they take no slot, so a page must show them as a warning.
    #[must_use]
    pub fn unknown_lines(&self) -> &[String] {
        &self.state().source.unknown
    }

    /// Whether the item has more prefixes or suffixes than its limit. A build item can have one
    /// line for 2 modifiers, and the engine then cannot read its modifiers exactly.
    #[must_use]
    pub fn is_over_limit(&self) -> bool {
        let (engine, item) = (self.game.engine(), self.item());
        Slot::ALL
            .iter()
            .any(|&slot| item.count(slot) > engine.slot_limit(item, slot))
    }

    /// The text of the item, as a build stores it.
    ///
    /// # Errors
    ///
    /// Returns an error when the item has a modifier that is not revealed.
    pub fn item_text(&self) -> Result<String, BenchError> {
        let state = self.state();
        let crafted = CraftedItem {
            item: state.item.clone(),
            rolls: state.rolls.clone(),
            unmatched: Vec::new(),
        };
        let text = write_crafted_item(self.game.game_data(), &state.source.text, &crafted)?;
        Ok(text)
    }

    /// Whether the item came from a build item, which it can replace.
    #[must_use]
    pub const fn can_replace(&self) -> bool {
        self.origin.is_some()
    }
}

impl CraftingGame {
    /// A normal item of the base at `base`, as the bench starts it. Its base text can give it tags.
    pub(in crate::crafting) fn plain_item(&self, base: u32, item_level: u16) -> Option<CraftItem> {
        let state = CraftingBench::base_state(self, base, item_level).ok()?;
        Some(state.item)
    }
}

impl BuildSession {
    /// A bench with the item `item_id` of the active build.
    ///
    /// # Errors
    ///
    /// Returns an error when the build is not of the game of `game`, or when the item is missing,
    /// unique, or of an unknown base.
    pub fn craft_build_item(
        &self,
        game: &Arc<CraftingGame>,
        item_id: u32,
        seed: u64,
    ) -> Result<CraftingBench, SessionError> {
        let (build, text) = {
            let state = self.lock()?;
            check_game(game, state.active_game())?;
            let text = build_item_text(&state, item_id)?.to_owned();
            (state.open_build_id(), text)
        };
        let mut bench = CraftingBench::from_text(Arc::clone(game), &text, seed)?;
        bench.origin = Some(Origin {
            build,
            item_id,
            texts: Arc::new(Mutex::new(vec![text])),
        });
        Ok(bench)
    }

    /// Adds the item of `bench` to the active build as a new item. It is one undo step.
    ///
    /// # Errors
    ///
    /// Returns an error when the build is of the other game, or when the item has a modifier that
    /// is not revealed.
    pub fn add_crafted_item(&self, bench: &CraftingBench) -> Result<BuildView, SessionError> {
        let text = bench.item_text()?;
        self.edit(|state| {
            check_game(&bench.game, state.active_game())?;
            state.add_item(&text)
        })
    }

    /// Puts the item of `bench` in place of the build item that it came from. It is one undo step.
    ///
    /// # Errors
    ///
    /// Returns an error when the item did not come from the active build, when the build item
    /// changed or is gone, or when the item has a modifier that is not revealed.
    pub fn replace_crafted_item(&self, bench: &CraftingBench) -> Result<BuildView, SessionError> {
        let origin = bench.origin.as_ref().ok_or_else(|| {
            BuildError::InvalidInput("the item did not come from a build".to_owned())
        })?;
        let text = bench.item_text()?;
        self.edit(|state| origin.replace(state, &text))
    }
}

fn build_item_text(state: &BuildState, item_id: u32) -> Result<&str, BuildError> {
    let doc = state.active_build().ok_or(BuildError::NoActiveBuild)?;
    let item = doc.items.iter().find(|item| item.id == item_id);
    let item =
        item.ok_or_else(|| BuildError::InvalidInput(format!("the build has no item {item_id}")))?;
    Ok(&item.text)
}

fn check_game(game: &CraftingGame, build: pob_core::Game) -> Result<(), BuildError> {
    if game.game() == build {
        return Ok(());
    }
    Err(BuildError::InvalidInput(
        "the build is of the other game".to_owned(),
    ))
}
