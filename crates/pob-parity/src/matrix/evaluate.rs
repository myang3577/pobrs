//! Evaluation of the cases.

use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use pob_app::GameBundle;
use pob_core::Game;

use super::base::render;
use super::case::{BaseBuild, Matrix, MatrixCase};
use crate::diff::{StatMismatch, compare_output};
use crate::snapshot::StatValue;
use crate::verify::evaluate_xml;

/// Nested tables of `mainOutput` that the matrix captures.
const NESTED: [&str; 3] = ["MainHand", "Minion", "OffHand"];

/// Result of one case.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Outcome {
    /// Every value matches.
    Pass,
    /// Upstream changes only values of nested tables that the engine does not emit.
    Uncompared,
    /// These values differ.
    Differ(Vec<StatMismatch>),
    /// The engine cannot calculate the build.
    Error(String),
}

impl Outcome {
    pub(super) const fn failed(&self) -> bool {
        matches!(self, Self::Differ(_) | Self::Error(_))
    }
}

/// Results of the cases of one game.
#[derive(Debug)]
pub(super) struct MatrixRun {
    /// Outcome of each case, in the order of [`Matrix::cases`].
    pub(super) outcomes: Vec<Outcome>,
    /// Base builds that do not match upstream, with the reason.
    pub(super) base_failures: Vec<String>,
    /// IDs of the nested tables that the engine does not emit.
    pub(super) missing_tables: Vec<String>,
}

impl MatrixRun {
    /// Returns the IDs of the failing cases, with the IDs of the missing nested tables.
    pub(super) fn failing_ids(&self, matrix: &Matrix) -> BTreeSet<String> {
        let failed = matrix.cases.iter().zip(&self.outcomes);
        failed
            .filter(|(_, outcome)| outcome.failed())
            .map(|(case, _)| case.id.clone())
            .chain(self.missing_tables.iter().cloned())
            .collect()
    }
}

/// Values and mismatches of one build, with the values of nested tables.
struct Comparison {
    mismatches: Vec<StatMismatch>,
    /// Nested tables that the engine emits for this build.
    emitted: BTreeSet<&'static str>,
}

fn nested_table(key: &str) -> Option<&'static str> {
    let (prefix, _) = key.split_once('.')?;
    NESTED.into_iter().find(|name| *name == prefix)
}

fn panic_message(payload: &(dyn Any + Send)) -> String {
    let text = payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_owned()));
    format!("the engine panicked: {}", text.unwrap_or_default())
}

/// Values that upstream has for a case.
fn expected_output(base: &BaseBuild, case: &MatrixCase) -> BTreeMap<String, StatValue> {
    let mut expected = base.output.clone();
    for (key, value) in &case.output {
        match value {
            Some(value) => expected.insert(key.clone(), value.clone()),
            None => expected.remove(key),
        };
    }
    expected
}

fn compare(
    base: &BaseBuild,
    set: &BTreeMap<String, String>,
    expected: &BTreeMap<String, StatValue>,
    bundle: &GameBundle,
) -> Result<Comparison, String> {
    let xml = render(&base.text, set)?;
    let actual = catch_unwind(AssertUnwindSafe(|| evaluate_xml(&xml, bundle)))
        .map_err(|payload| panic_message(&*payload))?
        .map_err(|(_, message)| message)?
        .0;
    Ok(Comparison {
        mismatches: compare_output("", expected, &actual).mismatches,
        emitted: actual.keys().filter_map(|key| nested_table(key)).collect(),
    })
}

/// Calls `work` for every item on all cores. Returns the results in item order.
fn parallel<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::with_capacity(items.len()));
    let workers = thread::available_parallelism().map_or(1, usize::from);
    thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some((index, item)) = {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    items.get(index).map(|item| (index, item))
                } {
                    let result = work(item);
                    done.lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .push((index, result));
                }
            });
        }
    });
    let mut results = done
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    results.sort_by_key(|(index, _)| *index);
    results.into_iter().map(|(_, result)| result).collect()
}

/// Returns why a base does not match upstream.
fn base_failure(name: &str, base: &BaseBuild, bundle: &GameBundle) -> Option<String> {
    match compare(base, &BTreeMap::new(), &base.output, bundle) {
        Err(message) => Some(format!("{name}: {message}")),
        Ok(comparison) => {
            let keys: Vec<_> = comparison
                .mismatches
                .iter()
                .filter(|m| nested_table(&m.key).is_none())
                .map(|m| m.key.as_str())
                .collect();
            (!keys.is_empty()).then(|| format!("{name}: {}", keys.join(", ")))
        }
    }
}

/// Nested tables that the engine emits for no case and that upstream has.
fn missing_tables(
    matrix: &Matrix,
    comparisons: &[Result<Comparison, String>],
) -> Vec<&'static str> {
    let emitted: BTreeSet<_> = comparisons
        .iter()
        .flatten()
        .flat_map(|comparison| comparison.emitted.iter().copied())
        .collect();
    let case_keys = matrix.cases.iter().flat_map(|case| case.output.keys());
    let base_keys = matrix.bases.values().flat_map(|base| base.output.keys());
    let upstream: BTreeSet<_> = case_keys
        .chain(base_keys)
        .filter_map(|key| nested_table(key))
        .collect();
    upstream.difference(&emitted).copied().collect()
}

fn outcome(case: &MatrixCase, comparison: Result<Comparison, String>, missing: &[&str]) -> Outcome {
    let is_compared = |key: &str| nested_table(key).is_none_or(|table| !missing.contains(&table));
    match comparison {
        Err(message) => Outcome::Error(message),
        Ok(mut comparison) => {
            comparison.mismatches.retain(|m| is_compared(&m.key));
            if !comparison.mismatches.is_empty() {
                Outcome::Differ(comparison.mismatches)
            } else if case.output.keys().any(|key| is_compared(key)) {
                Outcome::Pass
            } else {
                Outcome::Uncompared
            }
        }
    }
}

/// ID of the ledger entry for a nested table that the engine does not emit.
fn table_id(game: Game, table: &str) -> String {
    format!("{game}/output/{table}")
}

/// Evaluates the bases and the cases of a game.
pub(super) fn run(matrix: &Matrix, bundle: &GameBundle) -> MatrixRun {
    let base_failures = matrix
        .bases
        .iter()
        .filter_map(|(name, base)| base_failure(name, base, bundle))
        .collect();
    let comparisons = parallel(&matrix.cases, |case| {
        let base = &matrix.bases[&case.base];
        compare(base, &case.set, &expected_output(base, case), bundle)
    });
    let missing = missing_tables(matrix, &comparisons);
    MatrixRun {
        outcomes: matrix
            .cases
            .iter()
            .zip(comparisons)
            .map(|(case, comparison)| outcome(case, comparison, &missing))
            .collect(),
        base_failures,
        missing_tables: missing
            .iter()
            .map(|table| table_id(matrix.game, table))
            .collect(),
    }
}
