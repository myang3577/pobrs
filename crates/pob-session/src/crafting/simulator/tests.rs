//! Tests of the simulator on the committed game data.

use std::sync::Arc;

use pob_build::{CancelToken, WorkProgress};
use pob_core::Game;
use pob_craft::item::{CraftItem, Rarity};
use pob_craft::plan::{Condition, CraftPlan, End, Go, PlanError, PlanLimit, PlanStep};
use pob_craft::target::{Requirement, Target};

use super::{SimulatorQuery, SimulatorView, end_text, go_text, simulate};
use crate::crafting::bench::CraftingBench;
use crate::crafting::prices::{PriceTable, PriceUnit, UserPrice};
use crate::crafting::tests::{TestResult, affix, base, method, shipped};
use crate::crafting::{CraftingGame, EstimateReason};

/// Uses Orbs of Alteration until the item has a high life modifier.
fn query(game: &CraftingGame) -> Result<SimulatorQuery, String> {
    let mut start = CraftItem::new(base(game, "Vaal Regalia")?, 86);
    start.rarity = Rarity::Magic;
    let life = ["IncreasedLife8", "IncreasedLife9", "IncreasedLife10"].map(|id| affix(game, id));
    let life = life.into_iter().collect::<Result<_, _>>()?;
    let goal = Condition::Has(Target::all(vec![Requirement(life)]));
    let alteration = method(game, &start, "Orb of Alteration")?;
    let price = UserPrice {
        amount: 1.0,
        unit: PriceUnit::Divine,
    };
    let mut prices = PriceTable::default();
    for line in game.engine().cost(&alteration) {
        prices.set_user_price(&line.base_id, Some(price));
    }
    Ok(SimulatorQuery {
        plan: CraftPlan {
            start,
            steps: vec![PlanStep {
                method: alteration,
                repeat_until: Some(goal.clone()),
                branches: Vec::new(),
                blocked: None,
            }],
            goal,
            limit: PlanLimit(10_000),
        },
        assumptions: game.engine().equal_assumptions(),
        prices,
        items: 500,
        seed: 4,
    })
}

#[test]
fn a_simulation_repeats_with_its_seed_and_prices_its_uses() -> TestResult {
    let game = shipped(Game::Poe1)?;
    let query = query(&game)?;
    let progress = WorkProgress::new();
    let report = simulate(&game, &query, &CancelToken::new(), &progress)?;
    assert_eq!((report.items(), progress.percent()), (500, 100));
    let again = simulate(&game, &query, &CancelToken::new(), &WorkProgress::new())?;
    assert_eq!(report, again);

    let view = SimulatorView::new(&game, &query, &report);
    assert_eq!(
        (view.items.as_str(), view.chance.as_str()),
        ("500", "100% ± 0.199%")
    );
    let (uses, cost) = (view.uses.ok_or("no uses")?, view.cost.ok_or("no cost")?);
    assert_eq!(cost.p50, format!("{} Divine Orbs", uses.p50));
    assert_eq!(view.cost_per_success, cost.mean);
    assert_eq!(view.used[0].name, "Orb of Alteration");
    assert_eq!(view.used[0].value, uses.mean);
    assert_eq!(
        view.used[0].base_id,
        "Metadata/Items/Currency/CurrencyRerollMagic"
    );
    assert_eq!(view.ends[0].name, "Finished");
    assert_eq!(
        (view.ends[0].share, view.ends[0].value.as_str()),
        (1.0, "100%")
    );
    let shares: Vec<f64> = view.modifiers.iter().map(|row| row.share).collect();
    assert!(shares.is_sorted_by(|a, b| a >= b) && shares.iter().all(|share| *share <= 1.0));
    assert!(view.modifiers[0].name.contains("maximum Life"));
    assert_eq!(view.reasons, [EstimateReason::ModCounts]);
    assert_eq!(view.missing_prices, [""; 0]);
    Ok(())
}

#[test]
fn a_canceled_simulation_reports_the_items_that_are_done() -> TestResult {
    let game = shipped(Game::Poe1)?;
    let mut query = query(&game)?;
    let cancel = CancelToken::new();
    cancel.cancel();
    let report = simulate(&game, &query, &cancel, &WorkProgress::new())?;
    assert_eq!(report.items(), 0);
    let view = SimulatorView::new(&game, &query, &report);
    assert_eq!(
        (view.chance.as_str(), view.cost_per_success.as_str()),
        ("", "Unknown")
    );

    query.plan.start.base = u32::MAX;
    let error = simulate(&game, &query, &CancelToken::new(), &WorkProgress::new());
    assert_eq!(error, Err(PlanError::UnknownBase(u32::MAX)));
    Ok(())
}

#[test]
fn an_accepted_item_does_not_claim_the_goal() {
    assert_eq!(go_text(Go::Finish), "Accept item");
    assert_eq!(go_text(Go::Step(0)), "Go to step 1");
    assert_eq!(end_text(End::GaveUp), "Gave up");
}

#[test]
fn a_plan_with_a_vaal_orb_counts_one_outcome() -> TestResult {
    let game = shipped(Game::Poe1)?;
    let mut query = query(&game)?;
    let orb = method(&game, &query.plan.start, "Vaal Orb: implicit outcome")?;
    query.items = 10;
    query.plan.steps.push(PlanStep {
        method: orb,
        repeat_until: None,
        branches: Vec::new(),
        blocked: None,
    });
    let report = simulate(&game, &query, &CancelToken::new(), &WorkProgress::new())?;
    let view = SimulatorView::new(&game, &query, &report);
    assert_eq!(view.steps[1].name, "Vaal Orb: implicit outcome");
    assert!(view.reasons.contains(&EstimateReason::OneOutcome));
    Ok(())
}

#[test]
fn failed_items_need_new_start_items() -> TestResult {
    let game = shipped(Game::Poe1)?;
    let mut query = query(&game)?;
    let start = game.price_id(&query.plan.start);
    let one = UserPrice {
        amount: 1.0,
        unit: PriceUnit::Divine,
    };
    query.prices.set_user_price(&start, Some(one));
    query.plan.limit = PlanLimit(5);
    let report = simulate(&game, &query, &CancelToken::new(), &WorkProgress::new())?;
    let failed = report.items() - report.finished();
    assert!(report.finished() > 0 && failed > 0);

    // The start item is a magic item, so the price of its base does not count.
    let view = SimulatorView::new(&game, &query, &report);
    assert_eq!(view.cost_per_success, "Unknown");
    assert!(view.reasons.contains(&EstimateReason::StartItemPrice));
    assert_eq!(view.missing_prices, [""; 0]);

    query.plan.start.rarity = Rarity::Normal;
    query.plan.steps.insert(
        0,
        PlanStep {
            method: method(&game, &query.plan.start, "Orb of Transmutation")?,
            repeat_until: None,
            branches: Vec::new(),
            blocked: None,
        },
    );
    for line in game.engine().cost(&query.plan.steps[0].method) {
        query.prices.set_user_price(&line.base_id, Some(one));
    }
    let report = simulate(&game, &query, &CancelToken::new(), &WorkProgress::new())?;
    let view = SimulatorView::new(&game, &query, &report);
    let used: u64 = report.used.values().map(|amounts| amounts.all).sum();
    let all = used + report.items() - report.finished();
    #[expect(clippy::cast_precision_loss, reason = "The counts are small.")]
    let expected = all as f64 / report.finished() as f64;
    let text = query.prices.unit.text(Some(expected));
    assert_eq!(view.cost_per_success, text);
    assert!(!view.reasons.contains(&EstimateReason::StartItemPrice));
    Ok(())
}

#[test]
fn a_normal_item_whose_base_gives_it_tags_has_the_price_of_its_base() -> TestResult {
    let game = shipped(Game::Poe2)?;
    let index = base(&game, "Runeforged Vile Robe")?;
    let bench = CraftingBench::from_base(Arc::clone(&game), index, 86, 1)?;
    let start = bench.item().clone();
    assert_ne!(start.extra_tags, []);
    let mut query = SimulatorQuery {
        plan: CraftPlan {
            steps: vec![PlanStep::once(method(&game, &start, "Orb of Alchemy")?)],
            start,
            goal: Condition::Any(Vec::new()),
            limit: PlanLimit(1),
        },
        assumptions: game.engine().equal_assumptions(),
        prices: PriceTable::default(),
        items: 1,
        seed: 1,
    };
    let run = |query: &SimulatorQuery| {
        let report = simulate(&game, query, &CancelToken::new(), &WorkProgress::new())?;
        Ok::<_, PlanError>(SimulatorView::new(&game, query, &report))
    };
    let view = run(&query)?;
    assert!(!view.reasons.contains(&EstimateReason::StartItemPrice));
    assert!(
        view.missing_prices
            .contains(&"Runeforged Vile Robe".to_owned())
    );

    query.plan.start.rarity = Rarity::Rare;
    assert!(
        run(&query)?
            .reasons
            .contains(&EstimateReason::StartItemPrice)
    );
    Ok(())
}
