//! Differential stat comparison and scorecard aggregation.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::snapshot::{GoldenSnapshot, StatValue};

/// Numeric tolerances matching upstream `PoB` 4-decimal test precision.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ParityTolerance {
    /// Absolute difference allowed for numeric comparisons.
    pub abs_tol: f64,
    /// Relative difference allowed for numeric comparisons.
    pub rel_tol: f64,
}

impl Default for ParityTolerance {
    fn default() -> Self {
        Self {
            abs_tol: 1e-4,
            rel_tol: 1e-6,
        }
    }
}

/// Reason a single stat key failed parity verification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MismatchKind {
    /// Key exists in golden output but is absent from actual output.
    Missing,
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
    /// Expected golden value.
    pub expected: StatValue,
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

/// Checks whether two numeric values match within [`ParityTolerance`].
#[must_use]
pub fn numbers_match(expected: f64, actual: f64, tol: ParityTolerance) -> bool {
    if !expected.is_finite() || !actual.is_finite() {
        return false;
    }
    let diff = (actual - expected).abs();
    diff <= tol.abs_tol || diff <= tol.rel_tol * expected.abs()
}

fn compare_single_stat(
    expected: &StatValue,
    actual: &StatValue,
    tol: ParityTolerance,
) -> Option<MismatchKind> {
    match (expected, actual) {
        (StatValue::Bool(e), StatValue::Bool(a)) => (e != a).then_some(MismatchKind::ValueDiff),
        (StatValue::Text(e), StatValue::Text(a)) => (e != a).then_some(MismatchKind::ValueDiff),
        (StatValue::Number(e), StatValue::Number(a)) => {
            if !e.is_finite() || !a.is_finite() {
                Some(MismatchKind::NonFinite)
            } else if numbers_match(*e, *a, tol) {
                None
            } else {
                Some(MismatchKind::ValueDiff)
            }
        }
        _ => Some(MismatchKind::TypeMismatch),
    }
}

/// Compares actual calculated output against a [`GoldenSnapshot`].
#[must_use]
pub fn compare_snapshot(
    golden: &GoldenSnapshot,
    actual: &BTreeMap<String, StatValue>,
    tol: ParityTolerance,
) -> BuildParityReport {
    let mut matched_keys = 0_usize;
    let mut covered_keys = 0_usize;
    let mut mismatches = Vec::new();

    for (key, expected_val) in &golden.output {
        if let Some(actual_val) = actual.get(key) {
            covered_keys += 1;
            if let Some(kind) = compare_single_stat(expected_val, actual_val, tol) {
                mismatches.push(StatMismatch {
                    key: key.clone(),
                    kind,
                    expected: expected_val.clone(),
                    actual: Some(actual_val.clone()),
                });
            } else {
                matched_keys += 1;
            }
        } else {
            mismatches.push(StatMismatch {
                key: key.clone(),
                kind: MismatchKind::Missing,
                expected: expected_val.clone(),
                actual: None,
            });
        }
    }

    BuildParityReport {
        build_id: golden.build_id.clone(),
        total_keys: golden.output.len(),
        matched_keys,
        covered_keys,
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
