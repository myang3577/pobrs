//! Evaluation of the cases.

use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};

use pob_build::GameData;

use super::base::render;
use super::case::Matrix;
use crate::diff::{MismatchKind, StatMismatch, compare_key};
use crate::ledger::{Failures, KeyCounts, NESTED_TABLES, output_entry_id};
use crate::parallel::parallel;
use crate::snapshot::StatValue;
use crate::verify::{evaluate_xml, stat_value};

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
    /// Number of bases and cases that differ on each of the client keys. These differences are not
    /// in the outcomes and the base failures.
    pub(super) client_data: KeyCounts,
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
    /// Values that differ, without those of the client keys.
    mismatches: Vec<StatMismatch>,
    /// Client keys that differ.
    client_data: Vec<String>,
    /// Nested tables with a value that the engine does not emit.
    missing: BTreeSet<&'static str>,
    /// `true` if upstream changes a value that the engine emits, or that is not nested.
    has_compared_change: bool,
}

fn nested_table(key: &str) -> Option<&'static str> {
    let (prefix, _) = key.split_once('.')?;
    NESTED_TABLES.into_iter().find(|name| *name == prefix)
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

/// Removes the values of the client keys. Returns the keys.
fn take_client_keys(
    mismatches: &mut Vec<StatMismatch>,
    client_keys: &BTreeSet<String>,
) -> Vec<String> {
    mismatches
        .extract_if(.., |mismatch| client_keys.contains(&mismatch.key))
        .map(|mismatch| mismatch.key)
        .collect()
}

/// Compares a build file with upstream. `base` has the upstream values of the base, and `changes`
/// the upstream values that are not those of the base.
fn compare(
    xml: Result<String, String>,
    base: &BTreeMap<String, StatValue>,
    changes: &BTreeMap<String, Option<StatValue>>,
    game_data: &GameData,
    client_keys: &BTreeSet<String>,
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
        client_data: take_client_keys(&mut mismatches, client_keys),
        mismatches,
        has_compared_change: changes.keys().any(is_compared),
    })
}

/// Returns why a base does not match upstream.
fn base_failure(name: &str, comparison: &Result<Comparison, String>) -> Option<String> {
    match comparison {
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

/// Evaluates the bases and the cases of a game. A difference on one of `client_keys` is counted,
/// and is not a failure.
pub(super) fn run(
    matrix: &Matrix,
    game_data: &GameData,
    client_keys: &BTreeSet<String>,
) -> MatrixRun {
    let bases: Vec<_> = matrix.bases.iter().collect();
    let base_comparisons = parallel(&bases, |(_, base)| {
        let xml = render(&base.text, &BTreeMap::new());
        compare(xml, &base.output, &BTreeMap::new(), game_data, client_keys)
    });
    let base_failures = bases
        .iter()
        .zip(&base_comparisons)
        .filter_map(|((name, _), comparison)| base_failure(name, comparison))
        .collect();
    let comparisons = parallel(&matrix.cases, |case| {
        compare(
            matrix.render(case),
            matrix.base_output(case),
            &case.output,
            game_data,
            client_keys,
        )
    });
    let missing: BTreeSet<_> = comparisons
        .iter()
        .flatten()
        .flat_map(|comparison| comparison.missing.iter().copied())
        .collect();
    let mut client_data = KeyCounts::new();
    for comparison in base_comparisons.iter().chain(&comparisons).flatten() {
        for key in &comparison.client_data {
            *client_data.entry(key.clone()).or_insert(0) += 1;
        }
    }
    MatrixRun {
        outcomes: comparisons.into_iter().map(outcome).collect(),
        base_failures,
        missing_tables: missing
            .iter()
            .map(|table| output_entry_id(matrix.game, table))
            .collect(),
        client_data,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mismatch(key: &str, actual: Option<f64>) -> StatMismatch {
        StatMismatch {
            key: key.to_owned(),
            kind: match actual {
                Some(_) => MismatchKind::ValueDiff,
                None => MismatchKind::Missing,
            },
            expected: Some(StatValue::Number(1.0)),
            actual: actual.map(StatValue::Number),
        }
    }

    #[test]
    fn a_client_key_excuses_only_its_own_value() {
        let mut mismatches = vec![
            mismatch("MainHand.Speed", Some(2.0)),
            mismatch("OffHand.Speed", Some(2.0)),
            mismatch("Speed", Some(2.0)),
        ];
        let client_keys = BTreeSet::from(["MainHand.Speed".to_owned()]);
        assert_eq!(
            take_client_keys(&mut mismatches, &client_keys),
            ["MainHand.Speed"]
        );
        let keys: Vec<_> = mismatches.iter().map(|m| m.key.as_str()).collect();
        assert_eq!(keys, ["OffHand.Speed", "Speed"]);
    }

    #[test]
    fn a_nested_value_that_is_not_emitted_is_not_a_mismatch_of_the_case() {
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
