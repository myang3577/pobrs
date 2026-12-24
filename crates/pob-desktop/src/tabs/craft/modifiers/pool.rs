//! The modifiers of the pool with their chances, read in the background.

use std::collections::{HashMap, HashSet};

use pob_build::CancelToken;
use pob_core::Game;
use pob_craft::item::CraftItem;
use pob_craft::method::{Assumptions, Method, NotUsable};
use pob_craft::pool::AffixId;
use pob_craft::step::Step;
use pob_session::crafting::EstimateReason;
use pob_session::crafting::bench::CraftingBench;
use pob_session::crafting::pool::{PoolView, TierGroup, method_pool, next_modifier_pool};

/// What gives the modifiers of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Source {
    /// The next random modifier, from any method that takes it from the pool of the base.
    AnyRoll,
    /// One use of a method.
    Method {
        /// The method with its fossils and omens.
        method: Method,
        /// Its name.
        name: String,
    },
    /// A Divine Orb, which has no pool.
    NewValues,
}

/// What a list depends on.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Subject {
    pub(super) game: Game,
    pub(super) item: CraftItem,
    pub(super) assumptions: Assumptions,
    pub(super) source: Source,
}

/// The result for a [`Subject`].
pub(super) enum Outcome {
    /// The modifiers.
    Pool(Pool),
    /// Why there are none.
    Notice(String),
}

/// The modifiers that the page lists.
pub(super) struct Pool {
    /// The groups with the highest chance first.
    pub(super) groups: Vec<TierGroup>,
    /// Why the chances are estimates.
    pub(super) reasons: Vec<EstimateReason>,
    /// Whether the player chooses the modifier from the options of a reveal.
    pub(super) reveals: bool,
    /// The modifiers that the user cannot add to the item now.
    pub(super) add_blocked: HashMap<AffixId, NotUsable>,
    /// The modifiers of the item.
    pub(super) own: HashSet<AffixId>,
}

impl Outcome {
    /// Reads the modifiers for the item of `bench`. `None` after a cancel.
    pub(super) fn read(
        bench: &CraftingBench,
        source: &Source,
        cancel: &CancelToken,
    ) -> Option<Self> {
        let (view, reveals) = match source {
            Source::AnyRoll => (next_modifier_pool(bench.game(), bench.item()), false),
            Source::Method { method, name } => {
                let pool = method_pool(
                    bench.game(),
                    bench.item(),
                    method,
                    bench.assumptions(),
                    cancel,
                );
                match pool {
                    Ok(view) => (view?, reveals(bench, method)),
                    Err(reason) => {
                        let text = format!("The item cannot take {name} now. {reason}.");
                        return Some(Self::Notice(text));
                    }
                }
            }
            Source::NewValues => {
                let text = "This orb gives new values. It adds no modifier.";
                return Some(Self::Notice(text.to_owned()));
            }
        };
        Some(if view.groups.is_empty() {
            Self::Notice("The item has no modifiers after it.".to_owned())
        } else {
            Self::Pool(Pool::new(bench, view, reveals))
        })
    }
}

fn reveals(bench: &CraftingBench, method: &Method) -> bool {
    let engine = bench.game().engine();
    engine
        .steps(bench.item(), method, bench.assumptions())
        .is_ok_and(|steps| steps.iter().any(|step| matches!(step, Step::Reveal { .. })))
}

impl Pool {
    fn new(bench: &CraftingBench, view: PoolView, reveals: bool) -> Self {
        let PoolView {
            mut groups,
            reasons,
        } = view;
        // The sort is stable, so groups with the same chance stay in the order of their texts.
        groups.sort_by(|a, b| b.chance.total_cmp(&a.chance));
        let affixes = groups
            .iter()
            .filter(|group| group.slot.is_some())
            .flat_map(|group| group.tiers.iter().map(|tier| tier.affix));
        Self {
            add_blocked: affixes
                .filter_map(|affix| Some((affix, bench.add_mod_blocked(affix)?)))
                .collect(),
            own: bench.mods().iter().filter_map(|row| row.affix).collect(),
            groups,
            reasons,
            reveals,
        }
    }

    /// Whether the chances come from real weights of the game client.
    pub(super) fn has_weights(&self) -> bool {
        !self.reasons.contains(&EstimateReason::Weights)
    }
}
