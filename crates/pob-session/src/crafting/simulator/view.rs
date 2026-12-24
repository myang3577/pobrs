//! What the simulator page shows of a report.

use std::collections::BTreeMap;

use pob_craft::odds::Basis;
use pob_craft::plan::{End, Go, PlanReport, Summary};
use pob_craft::step::Step;

use super::SimulatorQuery;
use crate::crafting::estimate::{EstimateReason, assumes_count, is_one_outcome};
use crate::crafting::steps::{is_plain, plain_items};
use crate::crafting::{CraftingGame, text};

/// The report of a simulation as texts. It sorts the costs of all items, so make it once for each
/// report.
#[derive(Debug, Clone, PartialEq)]
pub struct SimulatorView {
    /// Number of simulated items.
    pub items: String,
    /// The chance that an item finishes, with its standard error: `12.5% ± 0.3%`. It is
    /// `below 0.3%` when no item finished.
    pub chance: String,
    /// Method uses of a finished item. `None` when no item finished.
    pub uses: Option<SummaryText>,
    /// Cost of a finished item. `None` when no item finished or a price is missing.
    pub cost: Option<SummaryText>,
    /// Average cost of all items for each finished item. It has the failed items and their start
    /// items.
    pub cost_per_success: String,
    /// The steps of the plan, in order.
    pub steps: Vec<StepRow>,
    /// What the items used, on average for each finished item.
    pub used: Vec<ReportRow>,
    /// How the items ended.
    pub ends: Vec<ShareRow>,
    /// The modifiers of the finished items, the most frequent first.
    pub modifiers: Vec<ShareRow>,
    /// The modifiers of some finished items.
    pub examples: Vec<Vec<String>>,
    /// Names of the used items without a price.
    pub missing_prices: Vec<String>,
    /// Why the numbers are estimates.
    pub reasons: Vec<EstimateReason>,
}

/// The amount of an item that the plan used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportRow {
    /// `BaseItemTypes.Id` of the item.
    pub base_id: String,
    /// Name.
    pub name: String,
    /// Number.
    pub value: String,
}

/// How many of the items something is true for.
#[derive(Debug, Clone, PartialEq)]
pub struct ShareRow {
    /// What is true for them.
    pub name: String,
    /// The share from 0 to 1.
    pub share: f64,
    /// The share as text.
    pub value: String,
}

/// One step of the plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepRow {
    /// The name of its method.
    pub name: String,
    /// Average uses for each simulated item.
    pub uses: String,
    /// Why items could not take the method, and how often.
    pub skipped: Vec<(String, String)>,
}

/// The average and percentiles of a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SummaryText {
    /// Average.
    pub mean: String,
    /// Half of the items need this or less.
    pub p50: String,
    /// 90% of the items need this or less.
    pub p90: String,
    /// 99% of the items need this or less.
    pub p99: String,
}

impl SummaryText {
    fn new(summary: Summary, text: impl Fn(f64) -> String) -> Self {
        Self {
            mean: text(summary.mean),
            p50: text(summary.p50),
            p90: text(summary.p90),
            p99: text(summary.p99),
        }
    }
}

/// The text of how the work on an item ended.
#[must_use]
pub const fn end_text(end: End) -> &'static str {
    match end {
        End::Finished => "Finished",
        End::LastStep => "Goal not met after the last step",
        End::GaveUp => "Gave up",
        End::Limit => "Reached the limit of uses",
        End::Stuck => "No step can change the item",
    }
}

/// The text of where a branch goes. "Accept item" is a success, also when the item does not meet
/// the goal.
#[must_use]
pub fn go_text(go: Go) -> String {
    match go {
        Go::Next => "Go to the next step".to_owned(),
        Go::Step(step) => format!("Go to step {}", step + 1),
        Go::Restart => "Start again with a new item".to_owned(),
        Go::Finish => "Accept item".to_owned(),
        Go::GiveUp => "Give up".to_owned(),
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "Item counts are far below 2^53."
)]
fn ratio(count: u64, of: u64) -> f64 {
    count as f64 / of.max(1) as f64
}

/// Amounts by `BaseItemTypes.Id`.
type Used = BTreeMap<String, u64>;

impl SimulatorView {
    /// The texts of `report`, the result of `query`.
    #[must_use]
    pub fn new(game: &CraftingGame, query: &SimulatorQuery, report: &PlanReport) -> Self {
        let unit = query.prices.unit;
        let used = used_items(game, query, report);
        let start = game.price_id(&query.plan.start);
        let unknown_start = !is_plain(game, &query.plan.start) && used.contains_key(&start);
        let price = |base_id: &String| {
            let known = !unknown_start || *base_id != start;
            query.prices.price(base_id).filter(|_| known)
        };
        let (items, finished) = (report.items(), report.finished());
        let mut modifiers: Vec<_> = report.affixes.iter().collect();
        modifiers.sort_by_key(|&(affix, count)| (std::cmp::Reverse(*count), *affix));
        let cost_per_success = used
            .iter()
            .map(|(base_id, &all)| Some(price(base_id)?.0 * ratio(all, finished)))
            .sum::<Option<f64>>()
            .filter(|_| finished > 0);
        Self {
            items: text::number(ratio(items, 1)),
            chance: report.chance().map_or_else(String::new, |chance| {
                let value = text::percent(chance.chance);
                match chance.basis {
                    Basis::Exact => value,
                    Basis::Sampled { std_error, .. } => {
                        format!("{value} ± {}", text::percent(std_error))
                    }
                    Basis::UpperBound { .. } => format!("below {value}"),
                }
            }),
            uses: report
                .uses()
                .map(|uses| SummaryText::new(uses, text::number)),
            cost: report
                .cost()
                .map(|cost| SummaryText::new(cost, |amount| unit.text(Some(amount)))),
            cost_per_success: unit.text(cost_per_success),
            steps: steps(game, query, report),
            used: used
                .iter()
                .map(|(base_id, &all)| ReportRow {
                    base_id: base_id.clone(),
                    name: game.item_name(base_id).to_owned(),
                    value: if finished == 0 {
                        "∞".to_owned()
                    } else {
                        text::number(ratio(all, finished))
                    },
                })
                .collect(),
            ends: report
                .ends
                .iter()
                .map(|(&end, &count)| share_row(end_text(end).to_owned(), count, items))
                .collect(),
            modifiers: modifiers
                .into_iter()
                .map(|(&affix, &count)| share_row(game.affix_text(affix), count, finished))
                .collect(),
            examples: report
                .examples
                .iter()
                .map(|item| {
                    let affixes = item.affixes().chain(item.implicits.iter().copied());
                    affixes.map(|affix| game.affix_text(affix)).collect()
                })
                .collect(),
            missing_prices: used
                .keys()
                .filter(|base_id| price(base_id).is_none())
                .filter(|base_id| !unknown_start || **base_id != start)
                .map(|base_id| game.item_name(base_id).to_owned())
                .collect(),
            reasons: reasons(game, query)
                .into_iter()
                .chain(unknown_start.then_some(EstimateReason::StartItemPrice))
                .collect(),
        }
    }
}

fn share_row(name: String, count: u64, of: u64) -> ShareRow {
    let share = ratio(count, of);
    ShareRow {
        name,
        share,
        value: text::percent(share),
    }
}

/// The items that all simulated items used, by `BaseItemTypes.Id`. Each failed item needs a new
/// start item.
fn used_items(game: &CraftingGame, query: &SimulatorQuery, report: &PlanReport) -> Used {
    let mut used: Used = report
        .used
        .iter()
        .map(|(base_id, amounts)| (base_id.clone(), amounts.all))
        .collect();
    let failed = report.items() - report.finished();
    if failed > 0 {
        *used.entry(game.price_id(&query.plan.start)).or_default() += failed;
    }
    used
}

fn steps(game: &CraftingGame, query: &SimulatorQuery, report: &PlanReport) -> Vec<StepRow> {
    let steps = query.plan.steps.iter().zip(&report.steps);
    steps
        .map(|(step, counts)| StepRow {
            name: game.method_name(&step.method).unwrap_or_default(),
            uses: text::number(ratio(counts.uses, report.items())),
            skipped: counts
                .skipped
                .iter()
                .map(|(reason, &count)| (reason.to_string(), text::number(ratio(count, 1))))
                .collect(),
        })
        .collect()
}

/// A report always has the standard error of its chance, so that is not a reason here.
fn reasons(game: &CraftingGame, query: &SimulatorQuery) -> Vec<EstimateReason> {
    let engine = game.engine();
    let items = plain_items(&query.plan.start);
    let used: Vec<Vec<Step>> = query
        .plan
        .steps
        .iter()
        .flat_map(|step| items.iter().map(move |item| (item, &step.method)))
        .filter_map(|(item, method)| engine.steps(item, method, &query.assumptions).ok())
        .collect();
    let weights = engine
        .weights_are_estimates()
        .then_some(EstimateReason::Weights);
    let counts = used
        .iter()
        .flatten()
        .any(assumes_count)
        .then_some(EstimateReason::ModCounts);
    let outcome = used
        .iter()
        .any(|steps| is_one_outcome(steps))
        .then_some(EstimateReason::OneOutcome);
    weights.into_iter().chain(counts).chain(outcome).collect()
}
