//! The bench page: one item that the player crafts step by step.

mod edit;
mod state;
#[cfg(test)]
mod tests;
mod transfer;
#[cfg(test)]
mod transfer_tests;
mod view;

use std::sync::Arc;

use pob_build::BuildError;
use pob_craft::item::{CraftItem, Rarity};
use pob_craft::method::{Assumptions, Cost, Method, NotUsable, check_open};
use pob_craft::pool::AffixId;
use pob_craft::sampler::Sampler;

use super::CraftingGame;
use edit::Edit;
use state::State;
pub use view::{Change, ChoiceOption, ChoiceView, HistoryRow, MethodRow, ModRow};

/// `BaseItemTypes.Id` of the Divine Orb of both games.
pub const DIVINE_ORB: &str = "Metadata/Items/Currency/CurrencyModValues";

/// Why the bench cannot do an action. The text is for a tooltip or a message.
#[derive(Debug, thiserror::Error)]
pub enum BenchError {
    /// The item cannot take the method or the modifier.
    #[error("{0}")]
    NotUsable(NotUsable),
    /// The player must choose a modifier first.
    #[error("Choose a modifier first")]
    ChooseFirst,
    /// The item shows no modifiers to choose from, or not this one.
    #[error("There is no such modifier to choose")]
    NoChoice,
    /// The options cannot be replaced.
    #[error("The options cannot be rerolled")]
    NoReroll,
    /// The item has no modifier at this position.
    #[error("The item has no such modifier")]
    NoModifier,
    /// The item text does not work.
    #[error(transparent)]
    Item(#[from] BuildError),
}

impl From<NotUsable> for BenchError {
    fn from(reason: NotUsable) -> Self {
        Self::NotUsable(reason)
    }
}

/// What the player did.
#[derive(Debug, Clone, PartialEq)]
enum Action {
    Edit(Edit),
    Method(Method),
    /// Chose this modifier.
    Reveal(AffixId),
    /// Replaced the options of a reveal.
    RerollChoice,
    /// Used a Divine Orb.
    NewValues,
}

#[derive(Debug, Clone)]
struct Row {
    action: Action,
    /// The item after the action.
    state: State,
}

/// An item on the bench with its history. Every action is a row of the history. Undo and redo
/// show the stored results, and each new action has new random results.
#[derive(Debug, Clone)]
pub struct CraftingBench {
    game: Arc<CraftingGame>,
    assumptions: Assumptions,
    first: State,
    rows: Vec<Row>,
    /// Number of rows that are not undone.
    done: usize,
    seed: u64,
    /// The build item that the bench item came from.
    origin: Option<transfer::Origin>,
}

impl CraftingBench {
    /// The game data of the item.
    #[must_use]
    pub const fn game(&self) -> &Arc<CraftingGame> {
        &self.game
    }

    /// The item as the engine sees it, for the pool, calculator, and simulator pages.
    #[must_use]
    pub fn item(&self) -> &CraftItem {
        &self.state().item
    }

    /// The chances that the game client does not hold.
    #[must_use]
    pub const fn assumptions(&self) -> &Assumptions {
        &self.assumptions
    }

    /// Changes the assumptions of the next actions.
    pub fn set_assumptions(&mut self, assumptions: Assumptions) {
        self.assumptions = assumptions;
    }

    /// Uses `method` on the item. When it reveals modifiers, [`Self::choice`] then has them.
    ///
    /// # Errors
    ///
    /// Returns the reason when the item cannot take the method.
    pub fn apply(&mut self, method: &Method) -> Result<(), BenchError> {
        self.check_no_choice()?;
        let steps = self
            .game
            .engine()
            .steps(self.item(), method, &self.assumptions)?;
        self.act(|game, state, sampler| {
            state.run(game, &steps, sampler);
            Ok(Action::Method(method.clone()))
        })
    }

    /// Takes the option at `index` of [`Self::choice`].
    ///
    /// # Errors
    ///
    /// Returns an error when there is no such option.
    pub fn reveal(&mut self, index: usize) -> Result<(), BenchError> {
        self.act(|game, state, sampler| {
            let affix = state.choose(game, index, sampler);
            affix.map(Action::Reveal).ok_or(BenchError::NoChoice)
        })
    }

    /// Replaces the options of [`Self::choice`] with new ones.
    ///
    /// # Errors
    ///
    /// Returns an error when the method does not allow it.
    pub fn reroll_choice(&mut self) -> Result<(), BenchError> {
        self.act(|_, state, sampler| {
            let rerolled = state.reroll_choice(sampler);
            rerolled
                .then_some(Action::RerollChoice)
                .ok_or(BenchError::NoReroll)
        })
    }

    /// Uses a Divine Orb: all modifiers that are not fractured get new values.
    ///
    /// # Errors
    ///
    /// Returns the reason when the item cannot take it.
    pub fn reroll_values(&mut self) -> Result<(), BenchError> {
        self.check_no_choice()?;
        if let Some(reason) = self.reroll_values_blocked() {
            return Err(reason.into());
        }
        self.act(|game, state, sampler| {
            state.reroll_values(game, sampler);
            Ok(Action::NewValues)
        })
    }

    /// Why the item cannot take a Divine Orb.
    #[must_use]
    pub fn reroll_values_blocked(&self) -> Option<NotUsable> {
        let state = self.state();
        check_open(&state.item, &[Rarity::Magic, Rarity::Rare])
            .err()
            .or_else(|| (!state.has_values()).then_some(NotUsable::NothingToChange))
    }

    /// Whether there is an action to undo.
    #[must_use]
    pub const fn can_undo(&self) -> bool {
        self.done > 0
    }

    /// Whether there is an action to redo.
    #[must_use]
    pub const fn can_redo(&self) -> bool {
        self.done < self.rows.len()
    }

    /// Goes back to the item before the last action.
    pub const fn undo(&mut self) {
        self.done = self.done.saturating_sub(1);
    }

    /// Does the last undone action again, with the same result.
    pub const fn redo(&mut self) {
        if self.can_redo() {
            self.done += 1;
        }
    }

    /// Goes to the item after the first `rows` rows of the history.
    pub fn go_to(&mut self, rows: usize) {
        self.done = rows.min(self.rows.len());
    }

    /// Goes back to the item before the first method. The edits before it stay.
    pub fn restart(&mut self) {
        let edits = self.rows.iter();
        self.done = edits
            .take_while(|row| matches!(row.action, Action::Edit(_)))
            .count()
            .min(self.done);
    }

    /// What the actions that are not undone cost, one line for each item.
    #[must_use]
    pub fn used(&self) -> Vec<Cost> {
        let mut used: Vec<Cost> = Vec::new();
        for line in self.rows[..self.done]
            .iter()
            .flat_map(|row| self.cost_of(&row.action))
        {
            match used.iter_mut().find(|own| own.base_id == line.base_id) {
                Some(own) => own.count += line.count,
                None => used.push(line),
            }
        }
        used
    }

    fn cost_of(&self, action: &Action) -> Vec<Cost> {
        match action {
            Action::Method(method) => self.game.engine().cost(method),
            Action::NewValues => vec![Cost {
                base_id: DIVINE_ORB.to_owned(),
                count: 1,
            }],
            Action::Edit(_) | Action::Reveal(_) | Action::RerollChoice => Vec::new(),
        }
    }

    fn state(&self) -> &State {
        self.done
            .checked_sub(1)
            .and_then(|last| self.rows.get(last))
            .map_or(&self.first, |row| &row.state)
    }

    fn check_no_choice(&self) -> Result<(), BenchError> {
        if self.state().choice.is_some() {
            return Err(BenchError::ChooseFirst);
        }
        Ok(())
    }

    /// Does an action on a copy of the item, and adds it to the history when it works.
    fn act(
        &mut self,
        action: impl FnOnce(&CraftingGame, &mut State, &mut Sampler<'_>) -> Result<Action, BenchError>,
    ) -> Result<(), BenchError> {
        let game = Arc::clone(&self.game);
        let mut sampler = Sampler::new(game.engine(), self.seed);
        let next_seed = sampler.rng().next_u64();
        let mut state = self.state().clone();
        let action = action(&game, &mut state, &mut sampler)?;
        self.seed = next_seed;
        self.push(action, state);
        Ok(())
    }

    fn push(&mut self, action: Action, state: State) {
        self.rows.truncate(self.done);
        self.rows.push(Row { action, state });
        self.done = self.rows.len();
    }
}
