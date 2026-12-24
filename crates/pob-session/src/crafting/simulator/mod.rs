//! The simulator page: plays a crafting plan on many items.

#[cfg(test)]
mod tests;
mod view;

use std::sync::atomic::{AtomicUsize, Ordering};

use pob_build::{CancelToken, WorkProgress, available_workers, evaluate_parallel};
use pob_craft::method::Assumptions;
use pob_craft::plan::{CraftPlan, PlanError, PlanReport, Simulation};
use pob_craft::sampler::Sampler;

use super::CraftingGame;
use super::prices::PriceTable;
use super::steps::is_plain;
pub use view::{ReportRow, ShareRow, SimulatorView, StepRow, SummaryText, end_text, go_text};

/// The most threads of a simulation.
const MAX_WORKERS: usize = 8;
/// Parts of a simulation, each with its own seed. The number is fixed, so that the result does not
/// depend on the threads of the computer.
const PARTS: usize = 32;

/// What the simulator plays.
#[derive(Debug, Clone, PartialEq)]
pub struct SimulatorQuery {
    /// The plan.
    pub plan: CraftPlan,
    /// The chances that the client does not hold.
    pub assumptions: Assumptions,
    /// The prices.
    pub prices: PriceTable,
    /// Number of items.
    pub items: usize,
    /// Picks the random results. The same seed gives the same report.
    pub seed: u64,
}

/// Plays the plan on several threads. Call it on a background thread. After a cancel, the report
/// has the items that were done, and [`PlanReport::items`] is lower than the query asks for.
///
/// # Errors
///
/// Returns an error when the plan does not fit the game data.
pub fn simulate(
    game: &CraftingGame,
    query: &SimulatorQuery,
    cancel: &CancelToken,
    progress: &WorkProgress,
) -> Result<PlanReport, PlanError> {
    let engine = game.engine();
    let mut prices = query.prices.prices();
    if !is_plain(game, &query.plan.start) {
        prices.0.remove(&game.price_id(&query.plan.start));
    }
    query.plan.check(engine)?;
    let mut seeds = Sampler::new(engine, query.seed);
    let parts: Vec<(usize, u64, usize)> = (0..PARTS)
        .map(|part| {
            let items = query.items / PARTS + usize::from(part < query.items % PARTS);
            (part, seeds.rng().next_u64(), items)
        })
        .collect();
    let done = AtomicUsize::new(0);
    let play = |&(part, seed, items): &(usize, u64, usize)| {
        let (plan, assumptions) = (query.plan.clone(), query.assumptions.clone());
        let mut simulation = Simulation::new(engine, plan, assumptions, &prices, seed)?;
        for _ in 0..items {
            if cancel.is_canceled() {
                break;
            }
            simulation.run_chunk(1, cancel.flag());
            progress.advance(done.fetch_add(1, Ordering::Relaxed) + 1, query.items);
        }
        Ok((part, simulation.report().clone()))
    };
    let mut reports = evaluate_parallel(
        &parts,
        available_workers(MAX_WORKERS),
        || (),
        |(), part| Some(play(part)),
    )
    .into_iter()
    .collect::<Result<Vec<_>, _>>()?;
    reports.sort_by_key(|(part, _)| *part);
    let mut report = PlanReport::default();
    for (_, part) in reports {
        report.merge(part);
    }
    Ok(report)
}
