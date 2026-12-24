//! The item on the bench with its values, and how steps change it.

use std::slice;
use std::sync::Arc;

use pob_build::{CraftedItem, crafted_roll_count};
use pob_craft::item::{CraftItem, ItemMod};
use pob_craft::pool::AffixId;
use pob_craft::sampler::{Sampler, reveal};
use pob_craft::step::Step;

use crate::crafting::CraftingGame;

/// The item text that the crafted item changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Source {
    pub(super) text: String,
    /// Modifier lines that the engine does not know.
    pub(super) unknown: Vec<String>,
}

/// The item after an action.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct State {
    pub(super) item: CraftItem,
    /// The rolls of each modifier of `item` ([`CraftedItem::rolls`]).
    pub(super) rolls: Vec<Vec<f64>>,
    pub(super) source: Arc<Source>,
    /// What the player must choose before the next action.
    pub(super) choice: Option<Choice>,
}

/// The modifiers that a reveal shows.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Choice {
    pub(super) options: Vec<AffixId>,
    /// How often the player can still replace the options.
    pub(super) rerolls: u8,
    /// The steps that are left, from the reveal on.
    steps: Vec<Step>,
}

/// Random values for a modifier, in thousandths.
pub(super) fn random_rolls(
    game: &CraftingGame,
    affix: AffixId,
    sampler: &mut Sampler<'_>,
) -> Vec<f64> {
    (0..crafted_roll_count(game.game_data(), affix))
        .map(|_| (sampler.rng().unit() * 1_000.0).round() / 1_000.0)
        .collect()
}

impl State {
    pub(super) fn new(read: CraftedItem, text: String) -> Self {
        Self {
            item: read.item,
            rolls: read.rolls,
            source: Arc::new(Source {
                text,
                unknown: read.unmatched,
            }),
            choice: None,
        }
    }

    /// Does `steps` until the player must choose a modifier.
    pub(super) fn run(&mut self, game: &CraftingGame, steps: &[Step], sampler: &mut Sampler<'_>) {
        self.choice = None;
        for (at, step) in steps.iter().enumerate() {
            if matches!(step, Step::Reveal { .. }) {
                if let Some(choice) = self.show(&steps[at..], sampler) {
                    self.choice = Some(choice);
                    return;
                }
                continue;
            }
            let before = self.item.mods.clone();
            sampler.apply(&mut self.item, slice::from_ref(step), &|_, _| 0);
            self.keep_rolls(&before, |affix| random_rolls(game, affix, sampler));
        }
    }

    /// The options of the reveal at the start of `steps`, or `None` when it shows nothing.
    fn show(&self, steps: &[Step], sampler: &mut Sampler<'_>) -> Option<Choice> {
        let Some(Step::Reveal {
            options,
            guaranteed,
            rerolls,
            rule,
            ..
        }) = steps.first()
        else {
            return None;
        };
        let shown = sampler.reveal_options(&self.item, *options, guaranteed, rule);
        (!shown.is_empty()).then(|| Choice {
            options: shown,
            rerolls: *rerolls,
            steps: steps.to_vec(),
        })
    }

    /// Replaces the options of the choice. `false` when the player cannot do that.
    pub(super) fn reroll_choice(&mut self, sampler: &mut Sampler<'_>) -> bool {
        let Some(old) = self.choice.take_if(|choice| choice.rerolls > 0) else {
            return false;
        };
        let left = old.rerolls - 1;
        self.choice = self.show(&old.steps, sampler).map(|new| Choice {
            rerolls: left,
            ..new
        });
        true
    }

    /// Takes the option at `index`, then does the steps that are left. Gives the modifier.
    pub(super) fn choose(
        &mut self,
        game: &CraftingGame,
        index: usize,
        sampler: &mut Sampler<'_>,
    ) -> Option<AffixId> {
        let choice = self.choice.as_ref()?;
        let affix = *choice.options.get(index)?;
        let steps = choice.steps.clone();
        let Some(Step::Reveal { kind, .. }) = steps.first() else {
            return None;
        };
        let before = self.item.mods.clone();
        reveal(&mut self.item, affix, *kind);
        self.keep_rolls(&before, |affix| random_rolls(game, affix, sampler));
        self.run(game, &steps[1..], sampler);
        Some(affix)
    }

    /// Gives each modifier that is not in `before` new rolls. The others keep theirs.
    pub(super) fn keep_rolls(
        &mut self,
        before: &[ItemMod],
        mut new_rolls: impl FnMut(AffixId) -> Vec<f64>,
    ) {
        let old = std::mem::take(&mut self.rolls);
        self.rolls = self
            .item
            .mods
            .iter()
            .map(|item_mod| {
                let Some(affix) = item_mod.affix() else {
                    return Vec::new();
                };
                before
                    .iter()
                    .position(|other| other.affix() == Some(affix))
                    .and_then(|at| old.get(at).cloned())
                    .unwrap_or_else(|| new_rolls(affix))
            })
            .collect();
    }

    /// Gives every modifier that is not fractured new values, as a Divine Orb does.
    pub(super) fn reroll_values(&mut self, game: &CraftingGame, sampler: &mut Sampler<'_>) {
        for (item_mod, rolls) in self.item.mods.iter().zip(&mut self.rolls) {
            if let Some(affix) = item_mod.affix()
                && !item_mod.is_fractured()
            {
                *rolls = random_rolls(game, affix, sampler);
            }
        }
    }

    /// Whether a Divine Orb changes a value of the item.
    pub(super) fn has_values(&self) -> bool {
        let values = self.item.mods.iter().zip(&self.rolls);
        values
            .filter(|(item_mod, _)| !item_mod.is_fractured())
            .any(|(_, rolls)| !rolls.is_empty())
    }
}
