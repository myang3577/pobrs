//! Differential stat comparison and scorecard aggregation.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::snapshot::{GoldenSnapshot, StatValue};

/// Absolute tolerance for numeric comparisons.
pub const ABS_TOLERANCE: f64 = 1e-4;
/// Relative tolerance for numeric comparisons.
pub const REL_TOLERANCE: f64 = 1e-6;

/// Reason a single stat key failed parity verification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MismatchKind {
    /// Key exists in golden output but is absent from actual output.
    Missing,
    /// Upstream drops the key, and actual output has a value for it.
    NotDropped,
    /// Value types differ (for example, number vs boolean).
    TypeMismatch,
    /// Actual or expected numeric value is `NaN` or infinite.
    NonFinite,
    /// Values differ beyond configured tolerance.
    ValueDiff,
}

/// Detailed mismatch for a single output stat key.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatMismatch {
    /// Output key name from `mainOutput`.
    pub key: String,
    /// Classification of the mismatch.
    pub kind: MismatchKind,
    /// Expected golden value, or `None` for a key that upstream drops.
    pub expected: Option<StatValue>,
    /// Actual value produced by `pobrs`, if present.
    pub actual: Option<StatValue>,
}

/// Parity result for one build.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuildParityReport {
    /// Build identifier.
    pub build_id: String,
    /// Total scalar keys present in the golden snapshot.
    pub total_keys: usize,
    /// Number of keys matching within tolerance.
    pub matched_keys: usize,
    /// Number of golden keys present in actual output (matched or mismatched).
    pub covered_keys: usize,
    /// All stat mismatches for this build.
    pub mismatches: Vec<StatMismatch>,
}

impl BuildParityReport {
    /// Returns `true` when every golden stat matched.
    #[must_use]
    pub fn passed(&self) -> bool {
        self.mismatches.is_empty()
    }
}

/// Aggregated parity scorecard across a set of builds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParityScorecard {
    /// Number of builds evaluated.
    pub total_builds: usize,
    /// Number of builds with zero mismatches.
    pub passed_builds: usize,
    /// Sum of golden keys across all builds.
    pub total_keys: usize,
    /// Sum of matching keys across all builds.
    pub matched_keys: usize,
    /// Sum of covered keys across all builds.
    pub covered_keys: usize,
    /// Most frequent mismatching stat keys (`(key, count)`), sorted descending by count.
    pub top_mismatch_keys: Vec<(String, usize)>,
    /// Per-build detailed reports.
    pub builds: Vec<BuildParityReport>,
}

/// Checks whether two numeric values match within the fixed tolerances.
#[must_use]
pub fn numbers_match(expected: f64, actual: f64) -> bool {
    if !expected.is_finite() || !actual.is_finite() {
        return false;
    }
    let diff = (actual - expected).abs();
    diff <= ABS_TOLERANCE || diff <= REL_TOLERANCE * expected.abs()
}

fn compare_single_stat(expected: &StatValue, actual: &StatValue) -> Option<MismatchKind> {
    match (expected, actual) {
        (StatValue::Bool(e), StatValue::Bool(a)) => (e != a).then_some(MismatchKind::ValueDiff),
        (StatValue::Text(e), StatValue::Text(a)) => (e != a).then_some(MismatchKind::ValueDiff),
        (StatValue::Number(e), StatValue::Number(a)) => {
            if !e.is_finite() || !a.is_finite() {
                Some(MismatchKind::NonFinite)
            } else if numbers_match(*e, *a) {
                None
            } else {
                Some(MismatchKind::ValueDiff)
            }
        }
        _ => Some(MismatchKind::TypeMismatch),
    }
}

/// Returns `true` for a value that is equal to no value upstream. The golden files leave out the
/// numbers that are not finite.
fn is_absent(value: &StatValue) -> bool {
    match value {
        StatValue::Number(number) => !number.is_finite() || numbers_match(0.0, *number),
        StatValue::Bool(flag) => !flag,
        StatValue::Text(text) => text.is_empty(),
    }
}

/// Compares the value of one key with upstream. `expected` is `None` for a key that upstream
/// drops. Returns `None` when the values match.
#[must_use]
pub fn compare_key(
    key: &str,
    expected: Option<&StatValue>,
    actual: Option<StatValue>,
) -> Option<StatMismatch> {
    let kind = match (expected, &actual) {
        (Some(expected), Some(actual)) => compare_single_stat(expected, actual)?,
        (Some(_), None) => MismatchKind::Missing,
        (None, Some(actual)) if !is_absent(actual) => MismatchKind::NotDropped,
        (None, _) => return None,
    };
    Some(StatMismatch {
        key: key.to_owned(),
        kind,
        expected: expected.cloned(),
        actual,
    })
}

/// Compares actual calculated output against a [`GoldenSnapshot`].
#[must_use]
pub fn compare_snapshot(
    golden: &GoldenSnapshot,
    actual: &BTreeMap<String, StatValue>,
) -> BuildParityReport {
    let total_keys = golden.output.len();
    let mismatches: Vec<_> = golden
        .output
        .iter()
        .filter_map(|(key, expected)| compare_key(key, Some(expected), actual.get(key).cloned()))
        .collect();
    let missing = mismatches
        .iter()
        .filter(|mismatch| mismatch.kind == MismatchKind::Missing)
        .count();
    BuildParityReport {
        build_id: golden.build_id.clone(),
        total_keys,
        matched_keys: total_keys - mismatches.len(),
        covered_keys: total_keys - missing,
        mismatches,
    }
}

/// Aggregates individual build reports into a [`ParityScorecard`].
#[must_use]
pub fn build_scorecard(reports: Vec<BuildParityReport>) -> ParityScorecard {
    let mut passed_builds = 0_usize;
    let mut total_keys = 0_usize;
    let mut matched_keys = 0_usize;
    let mut covered_keys = 0_usize;
    let mut key_counts: BTreeMap<String, usize> = BTreeMap::new();

    for report in &reports {
        if report.passed() {
            passed_builds += 1;
        }
        total_keys += report.total_keys;
        matched_keys += report.matched_keys;
        covered_keys += report.covered_keys;
        for mismatch in &report.mismatches {
            *key_counts.entry(mismatch.key.clone()).or_insert(0) += 1;
        }
    }

    let mut top_mismatch_keys: Vec<(String, usize)> = key_counts.into_iter().collect();
    top_mismatch_keys.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    top_mismatch_keys.truncate(20);

    ParityScorecard {
        total_builds: reports.len(),
        passed_builds,
        total_keys,
        matched_keys,
        covered_keys,
        top_mismatch_keys,
        builds: reports,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_that_upstream_drops_must_be_absent_or_zero() {
        let kind = |actual| compare_key("Speed", None, actual).map(|mismatch| mismatch.kind);
        for absent in [
            StatValue::Number(0.0),
            StatValue::Number(f64::INFINITY),
            StatValue::Bool(false),
            StatValue::Text(String::new()),
        ] {
            assert_eq!(kind(Some(absent)), None);
        }
        assert_eq!(kind(None), None);
        for kept in [
            StatValue::Number(0.5),
            StatValue::Bool(true),
            StatValue::Text("5".to_owned()),
        ] {
            assert_eq!(kind(Some(kept)), Some(MismatchKind::NotDropped));
        }
    }
}
