//! The calculator page: the chance and the average cost of a target for each method.

mod combined;
mod targets;
#[cfg(test)]
mod tests;

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering as Atomic};

use pob_build::{CancelToken, WorkProgress, available_workers, evaluate_parallel};
use pob_craft::item::CraftItem;
use pob_craft::method::{Assumptions, Cost, Method, MethodGroup};
use pob_craft::odds::{Basis, Odds};
use pob_craft::sampler::Sampler;
use pob_craft::step::Step;
use pob_craft::target::Target;

use super::estimate::{EstimateReason, is_one_outcome};
use super::prices::PriceTable;
use super::steps::{before_random, is_plain};
use super::{CraftingGame, text};
pub use combined::combined_methods;
pub use targets::{TargetGroup, TargetTier, target_groups};

/// The most threads of a calculation.
const MAX_WORKERS: usize = 8;
/// Random results that show whether a method can repeat.
const REPEAT_SAMPLES: usize = 4;

/// What the calculator answers.
#[derive(Debug, Clone, PartialEq)]
pub struct CalculatorQuery {
    /// The item before the method.
    pub item: CraftItem,
    /// The wanted modifiers ([`TargetGroup::requirement`]).
    pub target: Target,
    /// Methods besides those of [`super::bench::CraftingBench::methods`], such as several fossils
    /// or a method with omens.
    pub extra: Vec<Method>,
    /// The chances that the client does not hold.
    pub assumptions: Assumptions,
    /// The prices.
    pub prices: PriceTable,
}

/// What the player does after a use without success.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Retry {
    /// Uses the method again on the same item.
    SameItem,
    /// Takes a new copy of the start item.
    NewItem,
}

impl Retry {
    /// The text for a page.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::SameItem => "Repeat on the same item",
            Self::NewItem => "Each attempt needs a new item",
        }
    }
}

/// The chance and cost of the target for one method.
#[derive(Debug, Clone, PartialEq)]
pub struct MethodOdds {
    /// The method.
    pub method: Method,
    /// Its name.
    pub name: String,
    /// Its group. `None` for a method of [`CalculatorQuery::extra`].
    pub group: Option<MethodGroup>,
    /// `BaseItemTypes.Id` of the item whose art stands for it.
    pub art: Option<String>,
    /// The chance of one use.
    pub odds: Odds,
    /// The text of the chance.
    pub chance_text: String,
    /// Average uses until the first success. It is a lower bound with an upper bound of the
    /// chance, and for one outcome of a method ([`EstimateReason::OneOutcome`]).
    pub attempts: f64,
    /// The text of the attempts.
    pub attempts_text: String,
    /// What the player does after a use without success.
    pub retry: Retry,
    /// Average cost until the first success in the unit of the prices. `None` when a price is
    /// missing, or when the price of the start item is unknown
    /// ([`EstimateReason::StartItemPrice`]). It is a lower bound when the attempts are one.
    pub cost: Option<f64>,
    /// The text of the cost.
    pub cost_text: String,
    /// Names of the items without a price.
    pub missing_prices: Vec<String>,
    /// Why the numbers are estimates.
    pub reasons: Vec<EstimateReason>,
}

/// The odds of each method that `item` can take and that can meet the target, the cheapest first.
/// Methods with an unknown cost follow, those with the best chance first. Then come methods whose
/// attempts and cost are lower bounds.
///
/// It uses several threads and can take some time, so call it on a background thread. `None` after
/// a cancel.
#[must_use]
pub fn calculate(
    game: &CraftingGame,
    query: &CalculatorQuery,
    cancel: &CancelToken,
    progress: &WorkProgress,
) -> Option<Vec<MethodOdds>> {
    let engine = game.engine();
    let listed = engine
        .methods(&query.item)
        .into_iter()
        .filter(|info| info.blocked.is_none())
        .map(|info| (info.method, Some(info.group), info.art));
    let extra = query.extra.iter().map(|method| {
        let art = engine.cost(method).first().map(|line| line.base_id.clone());
        (method.clone(), None, art)
    });
    let methods: Vec<_> = listed.chain(extra).collect();
    let done = AtomicUsize::new(0);
    let mut rows = evaluate_parallel(
        &methods,
        available_workers(MAX_WORKERS),
        || (),
        |(), (method, group, art)| {
            let row = method_odds(game, query, method, cancel).map(|row| MethodOdds {
                group: *group,
                art: art.clone(),
                ..row
            });
            progress.advance(done.fetch_add(1, Atomic::Relaxed) + 1, methods.len());
            row
        },
    );
    if cancel.is_canceled() {
        return None;
    }
    rows.sort_by(by_cost_and_chance);
    Some(rows)
}

fn by_cost_and_chance(a: &MethodOdds, b: &MethodOdds) -> Ordering {
    let cost = |row: &MethodOdds| row.cost.unwrap_or(f64::INFINITY);
    a.is_lower_bound()
        .cmp(&b.is_lower_bound())
        .then(cost(a).total_cmp(&cost(b)))
        .then(b.odds.chance.total_cmp(&a.odds.chance))
        .then_with(|| a.name.cmp(&b.name))
}

impl MethodOdds {
    /// Whether the real attempts and cost are higher than the shown ones.
    fn is_lower_bound(&self) -> bool {
        self.reasons.iter().any(|reason| {
            matches!(
                reason,
                EstimateReason::OneOutcome | EstimateReason::UpperBound { .. }
            )
        })
    }
}

/// `None` when the method cannot meet the target, or after a cancel.
fn method_odds(
    game: &CraftingGame,
    query: &CalculatorQuery,
    method: &Method,
    cancel: &CancelToken,
) -> Option<MethodOdds> {
    let engine = game.engine();
    let steps = engine.steps(&query.item, method, &query.assumptions).ok()?;
    let odds = engine.odds(&query.item, &steps, &query.target, cancel.flag())?;
    if odds.chance <= 0.0 {
        return None;
    }
    let retry = retry_of(game, query, method, &steps);
    let attempts = 1.0 / odds.chance;
    let mut reasons = EstimateReason::of(game, &steps, odds.basis);
    let new_items = match retry {
        Retry::SameItem => 0.0,
        Retry::NewItem => attempts - 1.0,
    };
    let (cost, missing) = if new_items > 0.0 && !is_plain(game, &query.item) {
        reasons.push(EstimateReason::StartItemPrice);
        let (_, missing) = average_cost(game, query, method, attempts, 0.0);
        (None, missing)
    } else {
        average_cost(game, query, method, attempts, new_items)
    };
    let below = match odds.basis {
        Basis::UpperBound { .. } => "<",
        Basis::Exact | Basis::Sampled { .. } => "",
    };
    let above = if is_one_outcome(&steps) || !below.is_empty() {
        ">"
    } else {
        ""
    };
    let cost_sign = if cost.is_some() { above } else { "" };
    Some(MethodOdds {
        method: method.clone(),
        name: game.method_name(method).unwrap_or_default(),
        group: None,
        art: None,
        odds,
        chance_text: format!("{below}{}", text::percent(odds.chance)),
        attempts,
        attempts_text: format!("{above}{}", text::number(attempts)),
        retry,
        cost,
        cost_text: format!("{cost_sign}{}", query.prices.unit.text(cost)),
        missing_prices: missing
            .iter()
            .map(|base_id| game.item_name(base_id).to_owned())
            .collect(),
        reasons,
    })
}

/// `item` before the first random step of `steps`, and the steps, both without the implicit
/// modifiers that the steps replace. Each use of an Eldritch Ember replaces that of the last use.
fn without_replaced(
    game: &CraftingGame,
    item: &CraftItem,
    mut steps: Vec<Step>,
) -> (CraftItem, Vec<Step>) {
    let mut item = before_random(game.engine(), item, &steps);
    for step in &mut steps {
        if let Step::SetImplicit { removes, .. } = step {
            item.implicits.retain(|affix| !removes.contains(affix));
            removes.clear();
        }
    }
    (item, steps)
}

/// Whether the method does the same to its own result as to the start item. Then each use has the
/// same chance.
fn retry_of(
    game: &CraftingGame,
    query: &CalculatorQuery,
    method: &Method,
    steps: &[Step],
) -> Retry {
    let engine = game.engine();
    let start = without_replaced(game, &query.item, steps.to_vec());
    let mut sampler = Sampler::new(engine, 1);
    let repeats = (0..REPEAT_SAMPLES).all(|_| {
        let mut result = query.item.clone();
        sampler.apply(&mut result, steps, &|item, shown| {
            query.target.choose(item, shown)
        });
        engine
            .steps(&result, method, &query.assumptions)
            .is_ok_and(|again| without_replaced(game, &result, again) == start)
    });
    if repeats {
        Retry::SameItem
    } else {
        Retry::NewItem
    }
}

/// The average cost of `attempts` uses and `new_items` plain bases, and the items without a
/// price.
fn average_cost(
    game: &CraftingGame,
    query: &CalculatorQuery,
    method: &Method,
    attempts: f64,
    new_items: f64,
) -> (Option<f64>, BTreeSet<String>) {
    let engine = game.engine();
    let uses = query.prices.total(&engine.cost(method));
    let mut cost = uses.amount.map(|amount| amount * attempts);
    let mut missing = uses.missing;
    if new_items > 0.0 {
        let line = Cost {
            base_id: game.price_id(&query.item),
            count: 1,
        };
        let item = query.prices.total(&[line]);
        cost = cost
            .zip(item.amount)
            .map(|(cost, item)| cost + item * new_items);
        missing.extend(item.missing);
    }
    (cost, missing)
}
