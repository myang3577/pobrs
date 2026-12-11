//! Evaluation of the cases.

use std::any::Any;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use pob_app::GameBundle;
use pob_core::Game;

use super::base::render;
use super::case::{BaseBuild, Matrix, MatrixCase};
use crate::diff::{MismatchKind, StatMismatch, compare_output};
use crate::snapshot::StatValue;
use crate::verify::evaluate_xml;

/// Nested tables of `mainOutput` that the matrix captures.
const NESTED: [&str; 3] = ["MainHand", "Minion", "OffHand"];

/// Result of one case.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Outcome {
    /// Every value matches.
    Pass,
    /// Upstream changes only nested values that the engine does not emit.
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
    /// IDs of the nested tables with a value that the engine does not emit.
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

/// Comparison of one build with upstream.
struct Comparison {
    /// Values that differ.
    mismatches: Vec<StatMismatch>,
    /// Nested tables with a value that the engine does not emit.
    missing: BTreeSet<&'static str>,
    /// `true` if upstream changes a value that the engine emits, or that is not nested.
    has_compared_change: bool,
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
fn expected_output<'a>(
    base: &'a BaseBuild,
    case: &MatrixCase,
) -> Cow<'a, BTreeMap<String, StatValue>> {
    let mut expected = base.output.clone();
    for (key, value) in &case.output {
        match value {
            Some(value) => expected.insert(key.clone(), value.clone()),
            None => expected.remove(key),
        };
    }
    Cow::Owned(expected)
}

/// Removes the nested values that the engine does not emit. Returns their tables.
fn take_missing_tables(mismatches: &mut Vec<StatMismatch>) -> BTreeSet<&'static str> {
    let mut missing = BTreeSet::new();
    mismatches.retain(|mismatch| match nested_table(&mismatch.key) {
        Some(table) if mismatch.kind == MismatchKind::Missing => {
            missing.insert(table);
            false
        }
        _ => true,
    });
    missing
}

fn compare(
    base: &BaseBuild,
    case: Option<&MatrixCase>,
    bundle: &GameBundle,
) -> Result<Comparison, String> {
    let (xml, expected) = match case {
        Some(case) => (render(&base.text, &case.set)?, expected_output(base, case)),
        None => (
            render(&base.text, &BTreeMap::new())?,
            Cow::Borrowed(&base.output),
        ),
    };
    let actual = catch_unwind(AssertUnwindSafe(|| evaluate_xml(&xml, bundle)))
        .map_err(|payload| panic_message(&*payload))?
        .map_err(|(_, message)| message)?
        .0;
    let mut mismatches = compare_output("", &expected, &actual).mismatches;
    let missing = take_missing_tables(&mut mismatches);
    let is_compared = |key: &String| nested_table(key).is_none() || actual.contains_key(key);
    Ok(Comparison {
        mismatches,
        missing,
        has_compared_change: case.is_some_and(|case| case.output.keys().any(is_compared)),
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
    match compare(base, None, bundle) {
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

fn outcome(comparison: Result<Comparison, String>) -> Outcome {
    match comparison {
        Err(message) => Outcome::Error(message),
        Ok(comparison) if !comparison.mismatches.is_empty() => {
            Outcome::Differ(comparison.mismatches)
        }
        Ok(comparison) if comparison.has_compared_change => Outcome::Pass,
        Ok(_) => Outcome::Uncompared,
    }
}

/// ID of the ledger entry for a nested table with a value that the engine does not emit.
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
        compare(&matrix.bases[&case.base], Some(case), bundle)
    });
    let missing: BTreeSet<_> = comparisons
        .iter()
        .flatten()
        .flat_map(|comparison| comparison.missing.iter().copied())
        .collect();
    MatrixRun {
        outcomes: comparisons.into_iter().map(outcome).collect(),
        base_failures,
        missing_tables: missing
            .iter()
            .map(|table| table_id(matrix.game, table))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_nested_value_that_is_not_emitted_is_not_a_mismatch_of_the_case() {
        let mismatch = |key: &str, actual: Option<f64>| StatMismatch {
            key: key.to_owned(),
            kind: match actual {
                Some(_) => MismatchKind::ValueDiff,
                None => MismatchKind::Missing,
            },
            expected: StatValue::Number(1.0),
            actual: actual.map(StatValue::Number),
        };
        let mut mismatches = vec![
            mismatch("Life", None),
            mismatch("MainHand.Speed", Some(2.0)),
            mismatch("Minion.Life", None),
        ];
        let missing = take_missing_tables(&mut mismatches);
        assert_eq!(missing, BTreeSet::from(["Minion"]));
        let keys: Vec<_> = mismatches.iter().map(|m| m.key.as_str()).collect();
        assert_eq!(keys, ["Life", "MainHand.Speed"]);
    }
}
