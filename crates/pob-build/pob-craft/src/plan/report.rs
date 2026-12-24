//! The results of a plan simulation.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::item::CraftItem;
use crate::method::NotUsable;
use crate::odds::{Odds, float};
use crate::pool::AffixId;

/// Example results that a report keeps.
const MAX_EXAMPLES: usize = 5;

/// How the work on an item ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum End {
    /// The item met the goal, or a branch accepted it.
    Finished,
    /// The last step was done, and the item did not meet the goal.
    LastStep,
    /// A branch gave up.
    GaveUp,
    /// The item reached the limit of method uses.
    Limit,
    /// The plan came back to the same step with the same item and used no method between.
    Stuck,
}

/// What happened in one step of the plan.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepReport {
    /// Method uses.
    pub uses: u64,
    /// How often the item could not take the method, for each reason.
    pub skipped: BTreeMap<NotUsable, u64>,
}

/// Amounts of an item that the plan used.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Amounts {
    /// For the items that finished.
    pub finished: u64,
    /// For all items.
    pub all: u64,
}

/// The average and percentiles of a value over the finished items.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    /// Average.
    pub mean: f64,
    /// Half of the items need this or less.
    pub p50: f64,
    /// 90% of the items need this or less.
    pub p90: f64,
    /// 99% of the items need this or less.
    pub p99: f64,
}

/// One simulated item.
pub(super) struct ItemResult {
    pub(super) end: End,
    pub(super) item: CraftItem,
    pub(super) uses: u32,
    /// What happened in each step of the plan.
    pub(super) steps: Vec<StepReport>,
    /// Price of all that the item used, or `None` when a price is missing.
    pub(super) cost: Option<f64>,
}

/// The results of the items that a simulation played.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanReport {
    /// Items by how they ended.
    pub ends: BTreeMap<End, u64>,
    /// Each step of the plan.
    pub steps: Vec<StepReport>,
    /// Currency and base items by `BaseItemTypes.Id`.
    pub used: BTreeMap<String, Amounts>,
    /// The items in `used` without a price.
    pub missing_prices: BTreeSet<String>,
    /// Finished items that have each modifier.
    pub affixes: BTreeMap<AffixId, u64>,
    /// The first finished items.
    pub examples: Vec<CraftItem>,
    /// Finished items by their method uses.
    uses: BTreeMap<u32, u64>,
    /// Costs of the finished items for which each price is known.
    costs: Vec<f64>,
}

impl PlanReport {
    pub(super) fn new(steps: usize) -> Self {
        Self {
            steps: vec![StepReport::default(); steps],
            ..Self::default()
        }
    }

    /// The simulated items.
    #[must_use]
    pub fn items(&self) -> u64 {
        self.ends.values().sum()
    }

    /// The items that finished.
    #[must_use]
    pub fn finished(&self) -> u64 {
        self.ends.get(&End::Finished).copied().unwrap_or(0)
    }

    /// The chance that an item finishes. `None` before the first item.
    #[must_use]
    pub fn chance(&self) -> Option<Odds> {
        let items = self.items();
        (items > 0).then(|| Odds::sampled(self.finished(), items))
    }

    /// Method uses of a finished item. `None` when no item finished.
    #[must_use]
    pub fn uses(&self) -> Option<Summary> {
        let uses: Vec<(f64, u64)> = self
            .uses
            .iter()
            .map(|(&uses, &items)| (f64::from(uses), items))
            .collect();
        summary(&uses)
    }

    /// Cost of a finished item, with its restarts and without the first base item. `None` when no
    /// item finished or when a price is missing.
    ///
    /// It sorts the costs of all items, so do not call it for each frame.
    #[must_use]
    pub fn cost(&self) -> Option<Summary> {
        if u64::try_from(self.costs.len()) != Ok(self.finished()) {
            return None;
        }
        let mut costs: Vec<(f64, u64)> = self.costs.iter().map(|&cost| (cost, 1)).collect();
        costs.sort_unstable_by(|(first, _), (second, _)| first.total_cmp(second));
        summary(&costs)
    }

    /// The share of the finished items that have `affix`, from 0 to 1.
    #[must_use]
    pub fn affix_share(&self, affix: AffixId) -> f64 {
        let hits = self.affixes.get(&affix).copied().unwrap_or(0);
        float(hits) / float(self.finished().max(1))
    }

    /// Adds the results of `other`, a report of the same plan and prices with another seed.
    pub fn merge(&mut self, other: Self) {
        add_counts(&mut self.ends, other.ends);
        self.add_steps(other.steps);
        for (base_id, more) in other.used {
            let amounts = self.used.entry(base_id).or_default();
            amounts.finished += more.finished;
            amounts.all += more.all;
        }
        self.missing_prices.extend(other.missing_prices);
        add_counts(&mut self.affixes, other.affixes);
        self.examples.extend(other.examples);
        self.examples.truncate(MAX_EXAMPLES);
        add_counts(&mut self.uses, other.uses);
        self.costs.extend(other.costs);
    }

    fn add_steps(&mut self, steps: Vec<StepReport>) {
        if self.steps.len() < steps.len() {
            self.steps.resize(steps.len(), StepReport::default());
        }
        for (step, more) in self.steps.iter_mut().zip(steps) {
            step.uses += more.uses;
            add_counts(&mut step.skipped, more.skipped);
        }
    }

    pub(super) fn add(&mut self, result: ItemResult) {
        *self.ends.entry(result.end).or_default() += 1;
        self.add_steps(result.steps);
        if result.end != End::Finished {
            return;
        }
        *self.uses.entry(result.uses).or_default() += 1;
        self.costs.extend(result.cost);
        let item = result.item;
        for affix in item.affixes().chain(item.implicits.iter().copied()) {
            *self.affixes.entry(affix).or_default() += 1;
        }
        if self.examples.len() < MAX_EXAMPLES {
            self.examples.push(item);
        }
    }
}

fn add_counts<Key: Ord>(counts: &mut BTreeMap<Key, u64>, more: BTreeMap<Key, u64>) {
    for (key, count) in more {
        *counts.entry(key).or_default() += count;
    }
}

/// Summarizes values with their item counts, sorted by value.
fn summary(values: &[(f64, u64)]) -> Option<Summary> {
    let items: u64 = values.iter().map(|&(_, count)| count).sum();
    let total: f64 = values
        .iter()
        .map(|&(value, count)| value * float(count))
        .sum();
    let percentile = |percent: u64| {
        let rank = (items * percent).div_ceil(100);
        let mut seen = 0;
        values
            .iter()
            .find(|&&(_, count)| {
                seen += count;
                seen >= rank
            })
            .map(|&(value, _)| value)
    };
    Some(Summary {
        mean: total / float(items),
        p50: percentile(50)?,
        p90: percentile(90)?,
        p99: percentile(99)?,
    })
}
