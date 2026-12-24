//! Plans on the small test game, whose chances follow from the weights.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use pob_data_gen::game_data::AffixSource;
use serde::{Deserialize, Serialize};

use super::{
    Branch, Cmp, Condition, CraftPlan, End, Go, PlanError, PlanLimit, PlanReport, PlanStep, Prices,
    Simulation, expected_cost,
};
use crate::Crafting;
use crate::item::{CraftItem, ModKind, Rarity};
use crate::method::{Assumptions, Cost, MethodInfo, NotUsable, Rules, check_open};
use crate::odds::{Basis, Odds};
use crate::pool::{AffixId, PoolRule, Slot};
use crate::sampler::Sampler;
use crate::step::{CountChances, ModFilter, RollCount, Step};
use crate::target::{Requirement, Target};
use crate::tests::fixtures::{crafting, id_of};

type TestResult = Result<(), Box<dyn std::error::Error>>;

static RUN: AtomicBool = AtomicBool::new(false);

/// The chance that [`TestMethod::Reforge`] gives `Fire`.
const FIRE: f64 = 400.0 / 2500.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum TestMethod {
    /// Makes a magic item with one new modifier. Costs one `reforge`.
    Reforge,
    /// Adds a modifier to a magic item. Costs two `add`.
    Add,
    /// Makes a rare item and shows a modifier of each prefix family. Costs nothing.
    Reveal,
}

impl Rules for TestMethod {
    fn list(_crafting: &Crafting, _item: &CraftItem) -> Vec<MethodInfo> {
        Vec::new()
    }

    fn steps(
        &self,
        crafting: &Crafting,
        item: &CraftItem,
        _assumptions: &Assumptions,
    ) -> Result<Vec<Step>, NotUsable> {
        let rule = PoolRule::of(&[AffixSource::Explicit]);
        let roll = |count| Step::Roll {
            count,
            rule: rule.clone(),
        };
        match self {
            Self::Reforge => Ok(vec![
                Step::Clear(ModFilter::default()),
                Step::SetRarity(Rarity::Magic),
                roll(RollCount::Total(CountChances::exactly(1))),
            ]),
            Self::Add => {
                check_open(item, &[Rarity::Magic])?;
                if crafting.open_sides(item, None).is_empty() {
                    return Err(NotUsable::NoOpenSlot);
                }
                Ok(vec![roll(RollCount::Add(1))])
            }
            Self::Reveal => Ok(vec![
                Step::SetRarity(Rarity::Rare),
                Step::AddUnrevealed {
                    count: RollCount::Add(1),
                    slot: Some(Slot::Prefix),
                },
                Step::Reveal {
                    guaranteed: Vec::new(),
                    rerolls: 0,
                    options: 3,
                    rule,
                    kind: ModKind::Rolled,
                },
            ]),
        }
    }

    fn cost(&self, _crafting: &Crafting) -> Vec<Cost> {
        let cost = |base_id: &str, count| Cost {
            base_id: base_id.to_owned(),
            count,
        };
        match self {
            Self::Reforge => vec![cost("reforge", 1)],
            Self::Add => vec![cost("add", 2)],
            Self::Reveal => Vec::new(),
        }
    }
}

fn has(id: &str) -> Condition {
    Condition::Has(Target::all(vec![Requirement(vec![id_of(id)])]))
}

const fn never() -> Condition {
    Condition::Any(Vec::new())
}

const fn always() -> Condition {
    Condition::All(Vec::new())
}

const fn step(method: TestMethod, branches: Vec<Branch>) -> PlanStep<TestMethod> {
    PlanStep {
        method,
        repeat_until: None,
        branches,
        blocked: None,
    }
}

fn repeat(method: TestMethod, until: Condition) -> PlanStep<TestMethod> {
    PlanStep {
        repeat_until: Some(until),
        ..step(method, Vec::new())
    }
}

fn plan(steps: Vec<PlanStep<TestMethod>>, goal: Condition) -> CraftPlan<TestMethod> {
    CraftPlan {
        start: CraftItem::new(0, 100),
        steps,
        goal,
        limit: PlanLimit(10_000),
    }
}

fn prices(prices: &[(&str, f64)]) -> Prices {
    let prices = prices.iter().map(|&(id, price)| (id.to_owned(), price));
    Prices(prices.collect())
}

fn all_prices() -> Prices {
    prices(&[("reforge", 0.3), ("add", 5.0), ("Test Ring", 7.0)])
}

fn simulate<'a>(
    crafting: &'a Crafting,
    plan: CraftPlan<TestMethod>,
    prices: &Prices,
    seed: u64,
) -> Result<Simulation<'a, TestMethod>, PlanError> {
    Simulation::new(crafting, plan, crafting.equal_assumptions(), prices, seed)
}

fn run(
    plan: CraftPlan<TestMethod>,
    prices: &Prices,
    items: u32,
) -> Result<PlanReport, Box<dyn std::error::Error>> {
    let crafting = crafting()?;
    let mut simulation = simulate(&crafting, plan, prices, 1)?;
    simulation.run_chunk(items, &RUN);
    Ok(simulation.report().clone())
}

fn std_error(odds: Odds) -> Result<f64, String> {
    match odds.basis {
        Basis::Sampled { std_error, .. } => Ok(std_error),
        _ => Err(format!("not an estimate: {odds:?}")),
    }
}

fn assert_near(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} is not {expected}"
    );
}

/// A plan that restarts until the first method gives `Fire`.
fn restart_plan() -> CraftPlan<TestMethod> {
    let restart = Branch {
        when: always(),
        go: Go::Restart,
    };
    plan(vec![step(TestMethod::Reforge, vec![restart])], has("Fire"))
}

#[test]
fn a_repeated_method_needs_the_geometric_number_of_uses() -> TestResult {
    let steps = vec![repeat(TestMethod::Reforge, has("Fire"))];
    let report = run(plan(steps, has("Fire")), &all_prices(), 40_000)?;
    assert_eq!((report.items(), report.finished()), (40_000, 40_000));
    let uses = report.uses().ok_or("no uses")?;
    // Five standard errors of the mean of a geometric distribution.
    let tolerance = 5.0 * (1.0 - FIRE).sqrt() / FIRE / 200.0;
    assert_near(uses.mean, 1.0 / FIRE, tolerance);
    // The first counts with 1 - 0.84^n of at least 0.5, 0.9, and 0.99. The share at 4 uses is
    // 0.502, so the median of a sample can be 5.
    assert_near(uses.p50, 4.0, 1.0);
    assert_near(uses.p90, 14.0, 0.0);
    assert_near(uses.p99, 27.0, 1.0);
    let cost = report.cost().ok_or("no cost")?;
    assert_near(cost.mean, uses.mean * 0.3, 1e-9);
    assert_near(cost.p90, 14.0 * 0.3, 1e-9);
    assert_near(report.affix_share(id_of("Fire")), 1.0, 0.0);
    assert_near(report.affix_share(id_of("Cold")), 0.0, 0.0);
    assert_eq!(report.examples.len(), 5);
    let expected = expected_cost(FIRE, &TestMethod::Reforge.cost(&crafting()?), &all_prices());
    assert_near(
        expected
            .and_then(|expected| expected.cost)
            .ok_or("no cost")?,
        0.3 / FIRE,
        1e-9,
    );
    Ok(())
}

#[test]
fn a_single_use_reports_the_chance() -> TestResult {
    let steps = vec![step(TestMethod::Reforge, Vec::new())];
    let report = run(plan(steps, has("Fire")), &all_prices(), 40_000)?;
    let chance = report.chance().ok_or("no items")?;
    let std_error = std_error(chance)?;
    assert_near(std_error, (FIRE * (1.0 - FIRE) / 40_000.0).sqrt(), 1e-4);
    assert_near(chance.chance, FIRE, 5.0 * std_error);
    assert_eq!(
        report.ends.get(&End::LastStep),
        Some(&(40_000 - report.finished()))
    );
    Ok(())
}

#[test]
fn a_plan_without_a_success_or_a_failure_is_not_certain() -> TestResult {
    let steps = || vec![step(TestMethod::Reforge, Vec::new())];
    let none = run(plan(steps(), never()), &all_prices(), 500)?;
    let bound = Odds {
        chance: 3.0 / 500.0,
        basis: Basis::UpperBound { items: 500 },
    };
    assert_eq!(none.chance(), Some(bound));
    let all = run(plan(steps(), always()), &all_prices(), 500)?;
    let chance = all.chance().ok_or("no items")?;
    assert_near(chance.chance, 1.0, 0.0);
    // One more hit and one more miss.
    let spread: f64 = 501.0 / 502.0;
    let expected = (spread * (1.0 - spread) / 500.0).sqrt();
    assert_near(std_error(chance)?, expected, 1e-15);
    Ok(())
}

#[test]
fn a_cancel_stops_the_work_on_an_item() -> TestResult {
    let crafting = crafting()?;
    let mut endless = plan(vec![repeat(TestMethod::Reforge, never())], never());
    endless.limit = PlanLimit(u32::MAX);
    let mut simulation = simulate(&crafting, endless, &all_prices(), 1)?;
    let empty = simulation.report().clone();
    let cancel = AtomicBool::new(false);
    let wait = thread::scope(|scope| {
        let work = scope.spawn(|| simulation.run_chunk(1, &cancel));
        thread::sleep(Duration::from_millis(20));
        cancel.store(true, Ordering::Relaxed);
        let start = Instant::now();
        work.join().map(|()| start.elapsed())
    });
    let wait = wait.map_err(|_| "the run failed")?;
    assert!(wait < Duration::from_millis(500), "{wait:?}");
    // The report has nothing of the unfinished item.
    assert_eq!(simulation.report(), &empty);
    Ok(())
}

#[test]
fn a_cancelled_chunk_plays_no_item() -> TestResult {
    let crafting = crafting()?;
    // The start item meets the goal, so the plan uses no method.
    let mut simulation = simulate(&crafting, plan(Vec::new(), always()), &all_prices(), 1)?;
    simulation.run_chunk(10, &AtomicBool::new(true));
    assert_eq!(simulation.report().items(), 0);
    simulation.run_chunk(10, &RUN);
    assert_eq!(simulation.report().items(), 10);
    Ok(())
}

#[test]
fn the_first_branch_that_applies_counts() -> TestResult {
    let branch = |when, go| Branch { when, go };
    let magic = || Condition::Rarity(Rarity::Magic);
    let end_of = |branches| -> Result<Vec<End>, Box<dyn std::error::Error>> {
        let steps = vec![step(TestMethod::Reforge, branches)];
        let report = run(plan(steps, never()), &all_prices(), 10)?;
        Ok(report.ends.into_keys().collect())
    };
    let finish_first = vec![
        branch(Condition::Not(Box::new(magic())), Go::GiveUp),
        branch(magic(), Go::Finish),
        branch(always(), Go::GiveUp),
    ];
    assert_eq!(end_of(finish_first)?, [End::Finished]);
    let give_up_first = vec![branch(magic(), Go::GiveUp), branch(magic(), Go::Finish)];
    assert_eq!(end_of(give_up_first)?, [End::GaveUp]);
    assert_eq!(end_of(vec![branch(never(), Go::Finish)])?, [End::LastStep]);
    let next_first = vec![branch(magic(), Go::Next), branch(magic(), Go::Finish)];
    assert_eq!(end_of(next_first)?, [End::LastStep]);
    // A branch passes over the step between.
    let steps = vec![
        step(TestMethod::Reforge, vec![branch(always(), Go::Step(2))]),
        step(TestMethod::Reforge, Vec::new()),
        step(TestMethod::Add, Vec::new()),
    ];
    let goal = Condition::Mods(Cmp::AtLeast, 2);
    let report = run(plan(steps, goal), &all_prices(), 100)?;
    let uses: Vec<u64> = report.steps.iter().map(|step| step.uses).collect();
    assert_eq!((uses, report.finished()), (vec![100, 0, 100], 100));
    Ok(())
}

#[test]
fn a_restart_costs_a_base_item() -> TestResult {
    let report = run(restart_plan(), &all_prices(), 5_000)?;
    let uses = report.uses().ok_or("no uses")?;
    let cost = report.cost().ok_or("no cost")?;
    // Each use but the last one is followed by a restart.
    assert_near(cost.mean, uses.mean * 0.3 + (uses.mean - 1.0) * 7.0, 1e-6);
    let reforges = report.used["reforge"];
    let bases = report.used["Test Ring"];
    assert_eq!(bases.finished, reforges.finished - 5_000);
    assert_eq!(bases.all, bases.finished);
    Ok(())
}

#[test]
fn an_item_that_reaches_the_limit_is_not_finished() -> TestResult {
    let mut limited = restart_plan();
    limited.limit = PlanLimit(3);
    let report = run(limited, &all_prices(), 40_000)?;
    let chance = report.chance().ok_or("no items")?;
    let expected = 1.0 - (1.0 - FIRE).powi(3);
    assert_near(chance.chance, expected, 5.0 * std_error(chance)?);
    assert_eq!(
        report.ends.get(&End::Limit),
        Some(&(40_000 - report.finished()))
    );
    assert_near(report.uses().ok_or("no uses")?.p99, 3.0, 0.0);
    let reforges = report.used["reforge"];
    assert!(reforges.all > reforges.finished);
    Ok(())
}

#[test]
fn a_method_that_the_item_cannot_take_is_skipped() -> TestResult {
    let steps = vec![
        repeat(TestMethod::Add, has("Fire")),
        step(TestMethod::Reforge, Vec::new()),
    ];
    let report = run(
        plan(steps, Condition::Mods(Cmp::Equal, 1)),
        &all_prices(),
        10,
    )?;
    assert_eq!(report.finished(), 10);
    assert_eq!(report.steps[0].uses, 0);
    assert_eq!(
        report.steps[0].skipped,
        BTreeMap::from([(NotUsable::Rarity, 10)])
    );
    assert!(!report.used.contains_key("add"));
    Ok(())
}

#[test]
fn a_plan_that_uses_no_method_ends() -> TestResult {
    for go in [Go::Step(0), Go::Restart] {
        let branch = step(TestMethod::Add, vec![Branch { when: always(), go }]);
        let blocked = PlanStep {
            blocked: Some(go),
            ..step(TestMethod::Add, Vec::new())
        };
        for only in [branch, blocked] {
            let report = run(plan(vec![only], never()), &all_prices(), 10)?;
            assert_eq!(report.ends, BTreeMap::from([(End::Stuck, 10)]));
            assert_eq!(report.uses(), None);
        }
    }
    Ok(())
}

#[test]
fn a_method_that_the_item_cannot_take_has_its_own_way_on() -> TestResult {
    let accept = Branch {
        when: always(),
        go: Go::Finish,
    };
    // The normal item cannot take the first step. After the second step, it can.
    let steps = |blocked| {
        let first = PlanStep {
            blocked,
            ..step(TestMethod::Add, vec![accept.clone()])
        };
        let back = Branch {
            when: always(),
            go: Go::Step(0),
        };
        vec![first, step(TestMethod::Reforge, vec![back])]
    };
    let report = run(plan(steps(Some(Go::Step(1))), never()), &all_prices(), 10)?;
    assert_eq!(report.finished(), 10);
    assert_eq!((report.steps[0].uses, report.steps[1].uses), (10, 10));

    let report = run(plan(steps(None), never()), &all_prices(), 10)?;
    assert_eq!(report.finished(), 10, "the branch counts without a way");
    assert_eq!((report.steps[0].uses, report.steps[1].uses), (0, 0));

    let crafting = crafting()?;
    let missing = simulate(
        &crafting,
        plan(steps(Some(Go::Step(2))), never()),
        &all_prices(),
        1,
    );
    assert_eq!(missing.err(), Some(PlanError::UnknownStep(2)));
    Ok(())
}

#[test]
fn a_reveal_takes_what_the_goal_wants() -> TestResult {
    let steps = vec![step(TestMethod::Reveal, Vec::new())];
    let report = run(plan(steps, has("Fire")), &all_prices(), 1_000)?;
    assert_eq!(report.finished(), 1_000);
    Ok(())
}

#[test]
fn a_seed_and_the_size_of_the_chunks_do_not_change_the_report() -> TestResult {
    let crafting = crafting()?;
    let mut whole = simulate(&crafting, restart_plan(), &all_prices(), 9)?;
    let mut chunks = simulate(&crafting, restart_plan(), &all_prices(), 9)?;
    let mut other = simulate(&crafting, restart_plan(), &all_prices(), 10)?;
    whole.run_chunk(300, &RUN);
    chunks.run_chunk(100, &RUN);
    chunks.run_chunk(200, &RUN);
    other.run_chunk(300, &RUN);
    assert_eq!(whole.report(), chunks.report());
    assert_ne!(whole.report(), other.report());
    Ok(())
}

#[test]
fn merged_reports_equal_one_run_with_both_seeds() -> TestResult {
    let crafting = crafting()?;
    let mut first = simulate(&crafting, restart_plan(), &all_prices(), 1)?;
    let mut second = simulate(&crafting, restart_plan(), &all_prices(), 2)?;
    first.run_chunk(200, &RUN);
    second.run_chunk(300, &RUN);
    let mut merged = first.report().clone();
    merged.merge(second.report().clone());
    first.sampler = Sampler::new(&crafting, 2);
    first.run_chunk(300, &RUN);
    assert_eq!(&merged, first.report());
    assert_eq!(merged.items(), 500);
    Ok(())
}

#[test]
fn a_missing_price_is_unknown() -> TestResult {
    let no_base = prices(&[("reforge", 0.3), ("Test Ring", f64::NAN)]);
    let report = run(restart_plan(), &no_base, 1_000)?;
    assert_eq!(report.cost(), None);
    assert!(report.uses().is_some());
    assert_eq!(Vec::from_iter(&report.missing_prices), ["Test Ring"]);
    // The plan does not restart, so it does not need the price.
    let steps = vec![repeat(TestMethod::Reforge, has("Fire"))];
    let report = run(plan(steps, has("Fire")), &no_base, 100)?;
    assert!(report.cost().is_some() && report.missing_prices.is_empty());

    let cost = TestMethod::Add.cost(&crafting()?);
    let unknown = expected_cost(0.5, &cost, &no_base).ok_or("no chance")?;
    assert_near(unknown.attempts, 2.0, 0.0);
    assert_eq!(unknown.cost, None);
    assert_eq!(Vec::from_iter(&unknown.missing_prices), ["add"]);
    assert_eq!(expected_cost(0.0, &cost, &no_base), None);
    Ok(())
}

#[test]
fn a_plan_that_does_not_fit_the_data_is_an_error() -> TestResult {
    let crafting = crafting()?;
    let error = |plan| simulate(&crafting, plan, &all_prices(), 1).err();
    assert_eq!(error(restart_plan()), None);
    let mut no_base = restart_plan();
    no_base.start.base = 2;
    assert_eq!(error(no_base), Some(PlanError::UnknownBase(2)));
    let mut no_affix = restart_plan();
    no_affix.goal = Condition::Not(Box::new(has("Other")));
    let unknown = AffixId(u32::MAX);
    assert_eq!(error(no_affix), Some(PlanError::UnknownAffix(unknown)));
    let mut no_step = restart_plan();
    no_step.steps[0].branches[0].go = Go::Step(1);
    assert_eq!(error(no_step), Some(PlanError::UnknownStep(1)));
    Ok(())
}

#[test]
fn plans_prices_and_reports_read_back_from_json() -> TestResult {
    let mut saved = restart_plan();
    saved.steps.push(repeat(
        TestMethod::Add,
        Condition::All(vec![
            Condition::OpenPrefixes(Cmp::AtMost, 1),
            Condition::Not(Box::new(Condition::OpenSuffixes(Cmp::Equal, 0))),
        ]),
    ));
    let text = serde_json::to_string(&saved)?;
    assert_eq!(serde_json::from_str::<CraftPlan<TestMethod>>(&text)?, saved);
    let text = serde_json::to_string(&all_prices())?;
    assert_eq!(serde_json::from_str::<Prices>(&text)?, all_prices());
    let report = run(saved, &all_prices(), 100)?;
    let text = serde_json::to_string(&report)?;
    assert_eq!(serde_json::from_str::<PlanReport>(&text)?, report);
    Ok(())
}
