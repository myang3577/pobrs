//! Plays a plan on many items.

use std::sync::atomic::{AtomicBool, Ordering};

use super::prices::Prices;
use super::report::{End, ItemResult, PlanReport, StepReport};
use super::{Condition, CraftPlan, Go, PlanError};
use crate::Crafting;
use crate::item::CraftItem;
use crate::method::{Assumptions, Method, Rules};
use crate::sampler::Sampler;
use crate::target::Target;

/// Plays a plan with random results.
///
/// It holds all its state, so a background thread can run it in chunks and show the report between
/// them.
/// Threads with different seeds can merge their reports ([`PlanReport::merge`]).
pub struct Simulation<'a, M = Method> {
    crafting: &'a Crafting,
    plan: CraftPlan<M>,
    assumptions: Assumptions,
    /// What each step chooses from a reveal.
    wanted: Vec<Target>,
    ledger: Ledger,
    pub(super) sampler: Sampler<'a>,
    report: PlanReport,
}

/// What a plan can use, numbered to count it fast.
struct Ledger {
    /// Id and price of each item. The first one is the base item.
    items: Vec<(String, Option<f64>)>,
    /// Number and amount of the items that one use of each step costs.
    steps: Vec<Vec<(usize, u64)>>,
}

/// The work on one item.
struct Walk {
    item: CraftItem,
    uses: u32,
    /// Amounts used, by the numbers of the ledger.
    amounts: Vec<u64>,
    /// What happened in each step of the plan.
    steps: Vec<StepReport>,
    /// Steps since the last method use.
    idle: usize,
}

/// How the uses of a step stopped.
enum Repeated {
    /// The step is done.
    Done,
    /// The item cannot take the method.
    Blocked,
    /// The work on the item is over.
    Ended(End),
}

/// The caller stopped the work on an item.
struct Cancelled;

fn check(cancel: &AtomicBool) -> Result<(), Cancelled> {
    if cancel.load(Ordering::Relaxed) {
        Err(Cancelled)
    } else {
        Ok(())
    }
}

impl Ledger {
    fn new<M: Rules>(crafting: &Crafting, plan: &CraftPlan<M>, prices: &Prices) -> Self {
        let base = crafting.base(plan.start.base).map_or_default(|base| {
            let id = base.def.base_id.as_ref();
            id.unwrap_or(&base.def.name).clone()
        });
        let mut ids = vec![base];
        let steps = plan
            .steps
            .iter()
            .map(|step| {
                let cost = step.method.cost(crafting);
                cost.into_iter()
                    .map(|line| {
                        let known = ids.iter().position(|id| *id == line.base_id);
                        let number = known.unwrap_or_else(|| {
                            ids.push(line.base_id);
                            ids.len() - 1
                        });
                        (number, u64::from(line.count))
                    })
                    .collect()
            })
            .collect();
        let items = ids
            .into_iter()
            .map(|id| {
                let price = prices.get(&id);
                (id, price)
            })
            .collect();
        Self { items, steps }
    }

    /// The price of `amounts`, or `None` when a price is missing.
    fn price(&self, amounts: &[u64]) -> Option<f64> {
        #[expect(clippy::cast_precision_loss, reason = "Amounts are far below 2^53.")]
        self.items
            .iter()
            .zip(amounts)
            .filter(|(_, amount)| **amount > 0)
            .map(|((_, price), amount)| price.map(|price| price * *amount as f64))
            .sum()
    }

    /// Adds `amounts` to the report.
    fn record(&self, amounts: &[u64], finished: bool, report: &mut PlanReport) {
        for ((id, price), &amount) in self.items.iter().zip(amounts) {
            if amount == 0 {
                continue;
            }
            if price.is_none() && !report.missing_prices.contains(id) {
                report.missing_prices.insert(id.clone());
            }
            if !report.used.contains_key(id) {
                report.used.insert(id.clone(), super::Amounts::default());
            }
            if let Some(used) = report.used.get_mut(id) {
                used.all += amount;
                used.finished += if finished { amount } else { 0 };
            }
        }
    }
}

impl<'a, M: Rules> Simulation<'a, M> {
    /// Creates a simulation. The same `seed` gives the same report.
    ///
    /// # Errors
    ///
    /// Returns an error when the plan does not fit the game data ([`CraftPlan::check`]).
    pub fn new(
        crafting: &'a Crafting,
        plan: CraftPlan<M>,
        assumptions: Assumptions,
        prices: &Prices,
        seed: u64,
    ) -> Result<Self, PlanError> {
        plan.check(crafting)?;
        let wanted = plan
            .steps
            .iter()
            .map(|step| {
                let mut wanted = Target::default();
                for condition in [&plan.goal].into_iter().chain(&step.repeat_until) {
                    condition.add_wanted_to(&mut wanted);
                }
                wanted
            })
            .collect();
        Ok(Self {
            crafting,
            assumptions,
            wanted,
            ledger: Ledger::new(crafting, &plan, prices),
            sampler: Sampler::new(crafting, seed),
            report: PlanReport::new(plan.steps.len()),
            plan,
        })
    }

    /// The results of all items so far.
    #[must_use]
    pub const fn report(&self) -> &PlanReport {
        &self.report
    }

    /// Plays the plan on this many more items, or fewer after a `cancel`. The report never has a
    /// part of an item.
    pub fn run_chunk(&mut self, items: u32, cancel: &AtomicBool) {
        for _ in 0..items {
            let mut walk = Walk {
                item: self.plan.start.clone(),
                uses: 0,
                amounts: vec![0; self.ledger.items.len()],
                steps: vec![StepReport::default(); self.plan.steps.len()],
                idle: 0,
            };
            let Ok(end) = self.play(&mut walk, cancel) else {
                return;
            };
            let finished = end == End::Finished;
            self.ledger
                .record(&walk.amounts, finished, &mut self.report);
            self.report.add(ItemResult {
                end,
                cost: self.ledger.price(&walk.amounts),
                item: walk.item,
                uses: walk.uses,
                steps: walk.steps,
            });
        }
    }

    fn play(&mut self, walk: &mut Walk, cancel: &AtomicBool) -> Result<End, Cancelled> {
        let mut at = 0;
        loop {
            check(cancel)?;
            if self.holds(&self.plan.goal, walk) {
                return Ok(End::Finished);
            }
            if at >= self.plan.steps.len() {
                return Ok(End::LastStep);
            }
            // Without a method use, the item is the one after the last use or the start item. Two
            // visits of each step cover both, so one more visit repeats a state.
            if walk.idle >= 2 * self.plan.steps.len() {
                return Ok(End::Stuck);
            }
            walk.idle += 1;
            let go = match self.repeat(at, walk, cancel)? {
                Repeated::Ended(end) => return Ok(end),
                Repeated::Blocked => self.plan.steps[at].blocked,
                Repeated::Done => None,
            };
            match go.or_else(|| self.branch(at, walk)) {
                None | Some(Go::Next) => at += 1,
                Some(Go::Step(step)) => at = step,
                Some(Go::Restart) => {
                    walk.item.clone_from(&self.plan.start);
                    walk.amounts[0] += 1;
                    at = 0;
                }
                Some(Go::Finish) => return Ok(End::Finished),
                Some(Go::GiveUp) => return Ok(End::GaveUp),
            }
        }
    }

    /// Uses the method of the step at `at` once or until its condition holds.
    fn repeat(
        &mut self,
        at: usize,
        walk: &mut Walk,
        cancel: &AtomicBool,
    ) -> Result<Repeated, Cancelled> {
        loop {
            check(cancel)?;
            let step = &self.plan.steps[at];
            let until = step.repeat_until.as_ref();
            if until.is_some_and(|until| self.holds(until, walk)) {
                return Ok(Repeated::Done);
            }
            let steps = match step
                .method
                .steps(self.crafting, &walk.item, &self.assumptions)
            {
                Ok(steps) => steps,
                Err(reason) => {
                    *walk.steps[at].skipped.entry(reason).or_default() += 1;
                    return Ok(Repeated::Blocked);
                }
            };
            if walk.uses >= self.plan.limit.0 {
                return Ok(Repeated::Ended(End::Limit));
            }
            let wanted = &self.wanted[at];
            self.sampler.apply(&mut walk.item, &steps, &|item, shown| {
                wanted.choose(item, shown)
            });
            walk.uses += 1;
            walk.idle = 0;
            walk.steps[at].uses += 1;
            for &(number, amount) in &self.ledger.steps[at] {
                walk.amounts[number] += amount;
            }
            if self.holds(&self.plan.goal, walk) {
                return Ok(Repeated::Ended(End::Finished));
            }
            if until.is_none() {
                return Ok(Repeated::Done);
            }
        }
    }

    fn branch(&self, at: usize, walk: &Walk) -> Option<Go> {
        let mut branches = self.plan.steps[at].branches.iter();
        branches
            .find(|branch| self.holds(&branch.when, walk))
            .map(|branch| branch.go)
    }

    fn holds(&self, condition: &Condition, walk: &Walk) -> bool {
        condition.holds(self.crafting, &walk.item)
    }
}
