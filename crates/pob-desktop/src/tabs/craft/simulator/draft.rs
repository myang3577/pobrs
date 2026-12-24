//! The plan that the user edits, and its way to and from the plan of the engine.

use pob_craft::item::CraftItem;
use pob_craft::method::Method;
use pob_craft::plan::{Branch, Condition, CraftPlan, Go, PlanLimit, PlanStep};
use pob_session::crafting::CraftingGame;

use super::check::Check;

/// The limit of uses of a new plan.
const DEFAULT_LIMIT: u32 = 10_000;

/// How often a step uses its method.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Use {
    /// Once.
    Once,
    /// Once. The check then chooses the way on.
    OnceThenCheck,
    /// Until the item meets the goal, which ends the plan.
    UntilGoal,
    /// Until the item meets the check.
    UntilCheck,
}

impl Use {
    pub(super) const ALL: [Self; 4] = [
        Self::Once,
        Self::OnceThenCheck,
        Self::UntilGoal,
        Self::UntilCheck,
    ];

    /// The text of the choice.
    pub(super) const fn text(self) -> &'static str {
        match self {
            Self::Once => "Use once",
            Self::OnceThenCheck => "Use once, then check",
            Self::UntilGoal => "Repeat until the goal",
            Self::UntilCheck => "Repeat until a condition",
        }
    }

    /// Whether the step has a check.
    pub(super) const fn has_check(self) -> bool {
        matches!(self, Self::OnceThenCheck | Self::UntilCheck)
    }
}

/// The place of a check in the plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CheckOf {
    /// The goal.
    Goal,
    /// The step at this position.
    Step(usize),
}

/// A way on from a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Way {
    /// After the step, or when the item meets its check.
    Success,
    /// When the item does not meet the check.
    Failure,
    /// When the item cannot take the method.
    Blocked,
}

/// A step of the plan. A way of `None` is the next step.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct DraftStep {
    pub(super) method: Method,
    pub(super) uses: Use,
    pub(super) check: Check,
    success: Option<Go>,
    failure: Option<Go>,
    blocked: Option<Go>,
}

impl DraftStep {
    pub(super) fn new(method: Method, uses: Use) -> Self {
        Self {
            method,
            uses,
            check: Check::default(),
            success: None,
            failure: None,
            blocked: None,
        }
    }

    /// The ways on that the step can take.
    pub(super) const fn ways(&self) -> &'static [Way] {
        match self.uses {
            Use::Once | Use::UntilCheck => &[Way::Success, Way::Blocked],
            Use::OnceThenCheck => &[Way::Success, Way::Failure, Way::Blocked],
            Use::UntilGoal => &[Way::Blocked],
        }
    }

    /// Where `way` goes. `None` is the next step. For [`Way::Blocked`], it is the way of an item
    /// that took the method.
    pub(super) const fn go(&self, way: Way) -> Option<Go> {
        match way {
            Way::Success => self.success,
            Way::Failure => self.failure,
            Way::Blocked => self.blocked,
        }
    }

    pub(super) const fn set_go(&mut self, way: Way, go: Option<Go>) {
        match way {
            Way::Success => self.success = go,
            Way::Failure => self.failure = go,
            Way::Blocked => self.blocked = go,
        }
    }

    /// Changes each step number with `find`. A way to a step without a new number goes to the next
    /// step.
    fn renumber(&mut self, find: impl Fn(usize) -> Option<usize>) {
        for go in [&mut self.success, &mut self.failure, &mut self.blocked] {
            if let Some(Go::Step(step)) = *go {
                *go = find(step).map(Go::Step);
            }
        }
    }

    fn step(&self) -> PlanStep {
        let branches = match self.uses {
            Use::Once | Use::UntilCheck => {
                let branch = |go| Branch {
                    when: Condition::All(Vec::new()),
                    go,
                };
                self.success.map(branch).into_iter().collect()
            }
            Use::OnceThenCheck => {
                let check = self.check.condition();
                let not = Condition::Not(Box::new(check.clone()));
                // Only the branches hold the check, so both are always there.
                let branch = |when, go: Option<Go>| Branch {
                    when,
                    go: go.unwrap_or(Go::Next),
                };
                vec![branch(check, self.success), branch(not, self.failure)]
            }
            Use::UntilGoal => Vec::new(),
        };
        PlanStep {
            repeat_until: match self.uses {
                Use::Once | Use::OnceThenCheck => None,
                // The plan ends at its goal, so the step needs no condition of its own.
                Use::UntilGoal => Some(Condition::Any(Vec::new())),
                Use::UntilCheck => Some(self.check.condition()),
            },
            branches,
            blocked: self.blocked,
            ..PlanStep::once(self.method.clone())
        }
    }

    fn of(step: PlanStep) -> Self {
        let mut own = Self::new(step.method, Use::Once);
        own.blocked = step.blocked;
        match step.repeat_until {
            Some(Condition::Any(none)) if none.is_empty() => own.uses = Use::UntilGoal,
            Some(until) => {
                own.uses = Use::UntilCheck;
                own.check = Check::of(until);
            }
            None => {}
        }
        for Branch { when, go } in step.branches {
            let go = (go != Go::Next).then_some(go);
            match when {
                Condition::Not(check) => {
                    own.uses = Use::OnceThenCheck;
                    own.check = Check::of(*check);
                    own.failure = go;
                }
                Condition::All(parts) if parts.is_empty() => own.success = go,
                check => {
                    own.uses = Use::OnceThenCheck;
                    own.check = Check::of(check);
                    own.success = go;
                }
            }
        }
        own
    }
}

/// The plan without its start item, which is the item on the bench.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Draft {
    pub(super) steps: Vec<DraftStep>,
    pub(super) goal: Check,
    pub(super) limit: u32,
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            steps: Vec::new(),
            goal: Check::default(),
            limit: DEFAULT_LIMIT,
        }
    }
}

impl Draft {
    pub(super) fn of(plan: CraftPlan) -> Self {
        Self {
            steps: plan.steps.into_iter().map(DraftStep::of).collect(),
            goal: Check::of(plan.goal),
            limit: plan.limit.0,
        }
    }

    pub(super) fn plan(&self, start: CraftItem) -> CraftPlan {
        CraftPlan {
            start,
            steps: self.steps.iter().map(DraftStep::step).collect(),
            goal: self.goal.condition(),
            limit: PlanLimit(self.limit),
        }
    }

    /// Adds steps with `methods`. A method that follows itself becomes one step that repeats it:
    /// the last step until the goal, and another step until a condition that the user must add.
    pub(super) fn add_methods(&mut self, methods: Vec<Method>) {
        for method in methods {
            match self.steps.last_mut() {
                Some(last) if last.method == method => last.uses = Use::UntilGoal,
                last => {
                    if let Some(last) = last
                        && last.uses == Use::UntilGoal
                    {
                        last.uses = Use::UntilCheck;
                    }
                    self.steps.push(DraftStep::new(method, Use::Once));
                }
            }
        }
    }

    pub(super) fn check_mut(&mut self, of: CheckOf) -> Option<&mut Check> {
        match of {
            CheckOf::Goal => Some(&mut self.goal),
            CheckOf::Step(at) => self.steps.get_mut(at).map(|step| &mut step.check),
        }
    }

    /// Why the plan cannot run on `item`.
    pub(super) fn problem(&self, game: &CraftingGame, item: &CraftItem) -> Option<String> {
        if self.steps.is_empty() {
            return Some("Add a step to the plan.".to_owned());
        }
        if self.goal.is_empty() {
            return Some("Add a condition to the goal.".to_owned());
        }
        let open = |step: &DraftStep| step.uses.has_check() && step.check.is_empty();
        if let Some(at) = self.steps.iter().position(open) {
            return Some(format!("Add a condition to step {}.", at + 1));
        }
        let met = self.goal.condition().holds(game.engine(), item);
        met.then(|| "The item on the bench already meets the goal.".to_owned())
    }

    /// Removes the step at `at`. The ways to it go to the next step.
    pub(super) fn remove_step(&mut self, at: usize) {
        if at >= self.steps.len() {
            return;
        }
        self.steps.remove(at);
        for step in &mut self.steps {
            step.renumber(|number| match number.cmp(&at) {
                std::cmp::Ordering::Less => Some(number),
                std::cmp::Ordering::Equal => None,
                std::cmp::Ordering::Greater => Some(number - 1),
            });
        }
    }

    /// Changes the places of the step at `at` and the one after it. The ways follow their steps.
    pub(super) fn swap_with_next(&mut self, at: usize) {
        if at + 1 >= self.steps.len() {
            return;
        }
        self.steps.swap(at, at + 1);
        for step in &mut self.steps {
            step.renumber(|number| {
                Some(match number {
                    _ if number == at => at + 1,
                    _ if number == at + 1 => at,
                    _ => number,
                })
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use pob_craft::item::{CraftItem, Rarity};
    use pob_craft::method::Method;
    use pob_craft::plan::{Cmp, Condition, Go};
    use pob_craft::poe1;
    use pob_craft::pool::AffixId;
    use pob_craft::target::Requirement;

    use super::{Draft, DraftStep, Use, Way};

    fn method(id: &str) -> Method {
        Method::Poe1(poe1::Method::Currency(id.to_owned()))
    }

    /// One step of each kind, with ways to other steps.
    fn draft() -> Draft {
        let mut draft = Draft::default();
        draft
            .goal
            .add_wanted(Requirement(vec![AffixId(1), AffixId(2)]));
        draft.goal.add_wanted(Requirement(vec![AffixId(3)]));
        draft.goal.set_needed(1);
        draft.goal.add_unwanted(Requirement(vec![AffixId(4)]));
        for (id, uses) in ["a", "b", "c", "d"].into_iter().zip(Use::ALL) {
            let mut step = DraftStep::new(method(id), uses);
            if uses.has_check() {
                step.check.add_state(Condition::Rarity(Rarity::Rare));
                step.check
                    .add_state(Condition::OpenPrefixes(Cmp::AtLeast, 1));
            }
            for (way, go) in step
                .ways()
                .iter()
                .zip([Go::Step(3), Go::Restart, Go::GiveUp])
            {
                step.set_go(*way, Some(go));
            }
            draft.steps.push(step);
        }
        draft
    }

    #[test]
    fn a_plan_of_the_engine_gives_the_same_draft() {
        let draft = draft();
        let plan = draft.plan(CraftItem::new(0, 86));
        assert_eq!(plan.steps.len(), 4);
        assert_eq!(Draft::of(plan), draft);

        // Only the failure has a way of its own.
        let mut draft = draft;
        draft.steps[1].set_go(Way::Success, None);
        assert_eq!(Draft::of(draft.plan(CraftItem::new(0, 86))), draft);

        // Both ways go to the next step, and the step keeps its check.
        draft.steps[1].set_go(Way::Failure, None);
        assert_eq!(Draft::of(draft.plan(CraftItem::new(0, 86))), draft);
    }

    #[test]
    fn ways_follow_their_steps() {
        let mut draft = draft();
        draft.swap_with_next(2);
        assert_eq!(draft.steps[0].go(Way::Success), Some(Go::Step(2)));
        draft.remove_step(0);
        assert_eq!(draft.steps[0].go(Way::Success), Some(Go::Step(1)));
        draft.remove_step(1);
        assert_eq!(draft.steps[0].go(Way::Success), None);
        assert_eq!(draft.steps[0].go(Way::Failure), Some(Go::Restart));
        draft.swap_with_next(1);
        assert_eq!(draft.steps.len(), 2, "the last step has no next one");
    }

    #[test]
    fn a_method_that_follows_itself_is_one_step() {
        let mut draft = Draft::default();
        draft.add_methods(["a", "b", "b", "b", "a", "a"].map(method).to_vec());
        let uses: Vec<Use> = draft.steps.iter().map(|step| step.uses).collect();
        assert_eq!(uses, [Use::Once, Use::UntilCheck, Use::UntilGoal]);
    }

    #[test]
    fn a_goal_that_needs_all_modifiers_needs_the_next_one_too() {
        let mut draft = Draft::default();
        for id in [1, 2, 3] {
            draft.goal.add_wanted(Requirement(vec![AffixId(id)]));
        }
        assert_eq!(draft.goal.needed(), 3);
        draft.goal.set_needed(2);
        draft.goal.add_wanted(Requirement(vec![AffixId(4)]));
        assert_eq!(draft.goal.needed(), 2);
        for _ in 0..3 {
            draft.goal.remove_wanted(0);
        }
        assert_eq!((draft.goal.wanted().len(), draft.goal.needed()), (1, 1));
    }
}
