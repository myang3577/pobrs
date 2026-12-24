//! Crafting plans: methods in an order with repeats, branches, and restarts. The simulation plays a
//! plan many times and reports the chance of its goal and what it costs.

mod condition;
mod prices;
mod report;
mod simulation;
#[cfg(test)]
mod tests;

use std::fmt;

use serde::{Deserialize, Serialize};

pub use condition::{Cmp, Condition};
pub use prices::{ExpectedCost, Prices, expected_cost};
pub use report::{Amounts, End, PlanReport, StepReport, Summary};
pub use simulation::Simulation;

use crate::Crafting;
use crate::item::CraftItem;
use crate::method::{Assumptions, Cost, Method, MethodInfo, NotUsable, Rules};
use crate::pool::AffixId;
use crate::step::Step;

/// How to craft an item.
///
/// The plan ends with success as soon as the item meets the goal. After the last step, an item that
/// does not meet it is a failure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CraftPlan<M = Method> {
    /// The item before the first step.
    pub start: CraftItem,
    /// The steps in order.
    pub steps: Vec<PlanStep<M>>,
    /// What the item must be.
    pub goal: Condition,
    /// When to stop work on an item.
    pub limit: PlanLimit,
}

/// One method of a plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanStep<M = Method> {
    /// The method.
    pub method: M,
    /// Uses the method until the item meets this, so not at all when the item meets it before.
    /// `None` uses it once.
    pub repeat_until: Option<Condition>,
    /// Where to go after the step. The first one that applies counts. Without one, the next step
    /// follows.
    pub branches: Vec<Branch>,
    /// Where to go when the item cannot take the method. It comes before the branches. `None`
    /// follows the branches, as after a use.
    pub blocked: Option<Go>,
}

/// A place to go after a step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Branch {
    /// When the branch applies.
    pub when: Condition,
    /// Where it goes.
    pub go: Go,
}

/// Where a branch goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Go {
    /// To the step after this one.
    Next,
    /// To the step at this position.
    Step(usize),
    /// To the first step with a new copy of the start item, which costs a base item.
    Restart,
    /// Stops with success, also when the item does not meet the goal.
    Finish,
    /// Stops without success.
    GiveUp,
}

/// The most method uses for one item, over all its restarts. An item that needs more is a failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PlanLimit(pub u32);

/// Why a plan cannot run with the game data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlanError {
    /// The data has no such base.
    UnknownBase(u32),
    /// The data has no such modifier.
    UnknownAffix(AffixId),
    /// A branch goes to a step that the plan does not have.
    UnknownStep(usize),
}

impl fmt::Display for PlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownBase(base) => write!(f, "The data has no base {base}"),
            Self::UnknownAffix(affix) => write!(f, "The data has no modifier {}", affix.0),
            Self::UnknownStep(step) => write!(f, "The plan has no step {}", step + 1),
        }
    }
}

impl std::error::Error for PlanError {}

impl<M> PlanStep<M> {
    /// Uses `method` once, then the next step follows.
    pub const fn once(method: M) -> Self {
        Self {
            method,
            repeat_until: None,
            branches: Vec::new(),
            blocked: None,
        }
    }
}

impl<M> CraftPlan<M> {
    /// Checks that the game data has the base and the modifiers, and that each branch goes to a
    /// step of the plan.
    ///
    /// # Errors
    ///
    /// Returns the first problem.
    pub fn check(&self, crafting: &Crafting) -> Result<(), PlanError> {
        let base = self.start.base;
        crafting.base(base).ok_or(PlanError::UnknownBase(base))?;
        let branches = || self.steps.iter().flat_map(|step| &step.branches);
        let blocked = self.steps.iter().filter_map(|step| step.blocked);
        let repeats = self
            .steps
            .iter()
            .filter_map(|step| step.repeat_until.as_ref());
        let conditions = repeats
            .chain(branches().map(|branch| &branch.when))
            .chain([&self.goal]);
        let mut affixes: Vec<AffixId> = self.start.affixes().collect();
        affixes.extend(&self.start.implicits);
        for condition in conditions {
            condition.for_each_target(&mut |target, _| {
                affixes.extend(target.required.iter().flat_map(|need| &need.0));
                affixes.extend(&target.blocked);
            });
        }
        if let Some(affix) = affixes
            .into_iter()
            .find(|affix| affix.index() >= crafting.affixes.len())
        {
            return Err(PlanError::UnknownAffix(affix));
        }
        for go in branches().map(|branch| branch.go).chain(blocked) {
            if let Go::Step(step) = go
                && step >= self.steps.len()
            {
                return Err(PlanError::UnknownStep(step));
            }
        }
        Ok(())
    }
}

impl Rules for Method {
    fn list(crafting: &Crafting, item: &CraftItem) -> Vec<MethodInfo> {
        crafting.methods(item)
    }

    fn steps(
        &self,
        crafting: &Crafting,
        item: &CraftItem,
        assumptions: &Assumptions,
    ) -> Result<Vec<Step>, NotUsable> {
        crafting.steps(item, self, assumptions)
    }

    fn cost(&self, crafting: &Crafting) -> Vec<Cost> {
        crafting.cost(self)
    }
}
