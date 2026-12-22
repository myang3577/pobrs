//! Evaluation of the cases.

use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};

use pob_build::GameData;
use pob_core::Game;

use super::base::render;
use super::case::{BaseBuild, Matrix};
use crate::diff::{MismatchKind, StatMismatch, compare_key};
use crate::ledger::Failures;
use crate::parallel::parallel;
use crate::snapshot::StatValue;
use crate::verify::{evaluate_xml, stat_value};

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
    /// Returns the failing cases with the keys that differ, and the IDs of the missing nested
    /// tables.
    pub(super) fn failures(&self, matrix: &Matrix) -> Failures {
        let cases = matrix.cases.iter().zip(&self.outcomes);
        cases
            .filter_map(|(case, outcome)| {
                let keys = match outcome {
                    Outcome::Differ(mismatches) => {
                        mismatches.iter().map(|m| m.key.clone()).collect()
                    }
                    Outcome::Error(_) => BTreeSet::new(),
                    Outcome::Pass | Outcome::Uncompared => return None,
                };
                Some((case.id.clone(), keys))
            })
            .chain(
                self.missing_tables
                    .iter()
                    .map(|id| (id.clone(), BTreeSet::new())),
            )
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

/// Compares a build file with upstream. `base` has the upstream values of the base, and `changes`
/// the upstream values that are not those of the base.
fn compare(
    xml: Result<String, String>,
    base: &BTreeMap<String, StatValue>,
    changes: &BTreeMap<String, Option<StatValue>>,
    game_data: &GameData,
) -> Result<Comparison, String> {
    let xml = xml?;
    let actual = catch_unwind(AssertUnwindSafe(|| evaluate_xml(&xml, game_data)))
        .map_err(|payload| panic_message(&*payload))?
        .map_err(|(_, message)| message)?;
    let same_as_base = base
        .iter()
        .filter(|(key, _)| !changes.contains_key(*key))
        .map(|(key, value)| (key, Some(value)));
    let replaced = changes.iter().map(|(key, value)| (key, value.as_ref()));
    let mut mismatches: Vec<_> = same_as_base
        .chain(replaced)
        .filter_map(|(key, expected)| compare_key(key, expected, stat_value(&actual, key)))
        .collect();
    mismatches.sort_by(|a, b| a.key.cmp(&b.key));
    let is_compared =
        |key: &String| nested_table(key).is_none() || stat_value(&actual, key).is_some();
    Ok(Comparison {
        missing: take_missing_tables(&mut mismatches),
        mismatches,
        has_compared_change: changes.keys().any(is_compared),
    })
}

/// Returns why a base does not match upstream.
fn base_failure(name: &str, base: &BaseBuild, game_data: &GameData) -> Option<String> {
    let xml = render(&base.text, &BTreeMap::new());
    match compare(xml, &base.output, &BTreeMap::new(), game_data) {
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
pub(super) fn run(matrix: &Matrix, game_data: &GameData) -> MatrixRun {
    let bases: Vec<_> = matrix.bases.iter().collect();
    let base_failures = parallel(&bases, |(name, base)| base_failure(name, base, game_data))
        .into_iter()
        .flatten()
        .collect();
    let comparisons = parallel(&matrix.cases, |case| {
        compare(
            matrix.render(case),
            matrix.base_output(case),
            &case.output,
            game_data,
        )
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
            expected: Some(StatValue::Number(1.0)),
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
