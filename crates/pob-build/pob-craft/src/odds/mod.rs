//! The chance that the steps of a method give a wanted item.
//!
//! The exact way follows every different result of the steps (`solver`). It joins modifiers that
//! no step and no part of the target can tell apart (`model`). When there are too many results,
//! random items give an estimate (`sampled`).

mod contexts;
mod model;
mod reveal;
mod roll;
mod sampled;
mod sink;
mod solver;
mod taken;
#[cfg(test)]
mod tests;

use std::sync::atomic::{AtomicBool, Ordering};

use crate::Crafting;
use crate::item::CraftItem;
use crate::pool::AffixId;
use crate::step::Step;
use crate::target::Target;

use contexts::Contexts;
use model::Model;
use solver::Solver;

/// A chance and how it was found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Odds {
    /// The chance, from 0 to 1.
    pub chance: f64,
    /// How it was found.
    pub basis: Basis,
}

/// How a chance was found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Basis {
    /// From every possible result.
    Exact,
    /// The share of random items.
    Sampled {
        /// Number of items.
        items: u64,
        /// Standard error of the chance.
        std_error: f64,
    },
    /// No random item was a success. The real chance is below this one with 95% confidence.
    UpperBound {
        /// Number of items.
        items: u64,
    },
}

/// Why the exact way has no result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stop {
    Cancelled,
    TooLarge,
}

fn check(cancel: &AtomicBool) -> Result<(), Stop> {
    if cancel.load(Ordering::Relaxed) {
        Err(Stop::Cancelled)
    } else {
        Ok(())
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "Item counts are far below 2^53."
)]
pub(crate) const fn float(count: u64) -> f64 {
    count as f64
}

impl Odds {
    const fn exact(chance: f64) -> Self {
        Self {
            chance: chance.clamp(0.0, 1.0),
            basis: Basis::Exact,
        }
    }
}

impl Crafting {
    /// The chance that `steps` change `item` into one that meets `target`. `None` after a cancel.
    #[must_use]
    pub fn odds(
        &self,
        item: &CraftItem,
        steps: &[Step],
        target: &Target,
        cancel: &AtomicBool,
    ) -> Option<Odds> {
        match self.exact_odds(item, steps, target, cancel) {
            Ok(chance) => Some(Odds::exact(chance)),
            Err(Stop::TooLarge) => sampled::odds(self, item, steps, target, cancel),
            Err(Stop::Cancelled) => None,
        }
    }

    /// The chance of each modifier to be on the item after `steps`, by modifier. It has no
    /// modifiers with the chance 0. A reveal keeps the first modifier that it shows. `None` after a
    /// cancel.
    #[must_use]
    pub fn chance_by_affix(
        &self,
        item: &CraftItem,
        steps: &[Step],
        cancel: &AtomicBool,
    ) -> Option<Vec<(AffixId, Odds)>> {
        let contexts = Contexts::new(self, item, steps, true, cancel).ok()?;
        match self.exact_by_affix(item, steps, &contexts, cancel) {
            Ok(chances) => Some(
                chances
                    .into_iter()
                    .map(|(affix, chance)| (affix, Odds::exact(chance)))
                    .collect(),
            ),
            Err(Stop::TooLarge) => {
                sampled::chance_by_affix(self, item, steps, &contexts.affixes(), cancel)
            }
            Err(Stop::Cancelled) => None,
        }
    }

    fn exact_odds(
        &self,
        item: &CraftItem,
        steps: &[Step],
        target: &Target,
        cancel: &AtomicBool,
    ) -> Result<f64, Stop> {
        let contexts = Contexts::new(self, item, steps, false, cancel)?;
        let model = Model::new(self, item, &contexts, Some(target))?;
        Ok(Solver::new(&model, cancel).run(item, steps)?.success())
    }

    fn exact_by_affix(
        &self,
        item: &CraftItem,
        steps: &[Step],
        contexts: &Contexts<'_>,
        cancel: &AtomicBool,
    ) -> Result<Vec<(AffixId, f64)>, Stop> {
        let model = Model::new(self, item, contexts, None)?;
        Ok(Solver::new(&model, cancel).run(item, steps)?.by_affix())
    }
}
