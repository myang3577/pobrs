//! Why a chance or a cost is an estimate.

use pob_craft::odds::Basis;
use pob_craft::step::{RollCount, Step};

use super::{CraftingGame, text};

/// A reason why a chance is not certain. A page shows the texts next to its numbers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EstimateReason {
    /// The client holds only which modifiers can roll.
    Weights,
    /// The client does not hold how often a new item has each number of modifiers.
    ModCounts,
    /// The chance is that inside one outcome of the method. The client does not hold how often
    /// this outcome occurs.
    OneOutcome,
    /// Each attempt needs a new copy of a start item that is not a plain base. The prices do not
    /// have such an item, so the cost is unknown.
    StartItemPrice,
    /// Random items gave the chance.
    Sampled {
        /// Number of items.
        items: u64,
        /// Standard error of the chance.
        std_error: f64,
    },
    /// No random item was a success, so the real chance is below the shown one.
    UpperBound {
        /// Number of items.
        items: u64,
    },
}

impl EstimateReason {
    /// A sentence that says it.
    #[must_use]
    pub fn text(&self) -> String {
        match self {
            Self::Weights => "The game client does not hold the modifier weights, so all \
                              modifiers have the same weight."
                .to_owned(),
            Self::ModCounts => "The game client does not hold the chances of the number of \
                                modifiers. They come from the assumptions."
                .to_owned(),
            Self::OneOutcome => "The game client does not hold how often this outcome of the \
                                 orb occurs. The chance applies only when it occurs, so the \
                                 attempts and the cost are lower bounds."
                .to_owned(),
            Self::StartItemPrice => "Each attempt needs a new copy of the start item. Its price \
                                     is unknown because it is not a plain base."
                .to_owned(),
            Self::Sampled { items, std_error } => format!(
                "From {} random items, with a standard error of {}.",
                text::count(*items),
                text::percent(*std_error)
            ),
            Self::UpperBound { items } => format!(
                "None of {} random items was a success. The real chance is lower.",
                text::count(*items)
            ),
        }
    }

    /// The reasons for a chance that comes from `steps`.
    pub(super) fn of(game: &CraftingGame, steps: &[Step], basis: Basis) -> Vec<Self> {
        let weights = game
            .engine()
            .weights_are_estimates()
            .then_some(Self::Weights);
        let counts = steps.iter().any(assumes_count).then_some(Self::ModCounts);
        let outcome = is_one_outcome(steps).then_some(Self::OneOutcome);
        let sampled = match basis {
            Basis::Exact => None,
            Basis::Sampled { items, std_error } => Some(Self::Sampled { items, std_error }),
            Basis::UpperBound { items } => Some(Self::UpperBound { items }),
        };
        [weights, counts, outcome, sampled]
            .into_iter()
            .flatten()
            .collect()
    }
}

/// Whether `steps` are only one outcome of a method: the one of a Vaal Orb that adds an implicit
/// modifier.
pub(super) fn is_one_outcome(steps: &[Step]) -> bool {
    let has = |wanted: fn(&Step) -> bool| steps.iter().any(wanted);
    has(|step| matches!(step, Step::SetImplicit { .. }))
        && has(|step| matches!(step, Step::Corrupt))
}

/// Whether the number of modifiers that `step` adds comes from the assumptions.
pub(super) fn assumes_count(step: &Step) -> bool {
    match step {
        Step::Roll { count, .. } | Step::AddUnrevealed { count, .. } => {
            matches!(count, RollCount::Total(_))
        }
        Step::Chance { steps, .. } => steps.iter().any(assumes_count),
        _ => false,
    }
}
