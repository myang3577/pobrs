//! Reusable JSON comparison with numeric-value equality (treating `1` and `1.0` as equal and
//! accepting floating-point rounding within `1e-12` from Lua's `%.14g` formatting).

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use serde::Serialize;
use serde_json::Value;

/// Maximum relative or absolute floating-point difference treated as equal (Lua `%.14g`).
const FLOAT_EPSILON: f64 = 1e-12;

/// Maximum number of differing paths kept in the JSON summary.
const MAX_REPORTED_DIFFS: usize = 50;

/// One difference between two JSON documents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct JsonDiff {
    /// JSON Pointer-style path of the differing value.
    pub(crate) path: String,
    /// Brief description of the mismatch.
    pub(crate) detail: String,
}

/// Result of comparing two JSON files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct JsonCompareReport {
    /// Whether the two documents are JSON-equal by numeric value.
    pub(crate) equal: bool,
    /// Total number of differing paths found.
    pub(crate) diff_count: usize,
    /// First differing paths (capped at [`MAX_REPORTED_DIFFS`]).
    pub(crate) sample_diffs: Vec<JsonDiff>,
}

/// Returns `true` when two JSON numbers are equal by value (within `1e-12` for non-integers).
#[must_use]
pub(crate) fn json_numbers_equal(left: &serde_json::Number, right: &serde_json::Number) -> bool {
    if left == right {
        return true;
    }
    let (Some(a), Some(b)) = (left.as_f64(), right.as_f64()) else {
        return false;
    };
    let diff = (a - b).abs();
    let scale = a.abs().max(b.abs()).max(1.0);
    diff <= FLOAT_EPSILON * scale
}

/// Returns `true` when two JSON values are recursively equal using numeric-value equality.
#[must_use]
pub(crate) fn json_values_equal(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Number(a), Value::Number(b)) => json_numbers_equal(a, b),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| json_values_equal(x, y))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(k, v)| b.get(k).is_some_and(|bv| json_values_equal(v, bv)))
        }
        _ => left == right,
    }
}

/// Compares two JSON files and returns a structured report.
///
/// # Errors
///
/// Returns an error if either file cannot be read or parsed as JSON.
pub(crate) fn compare_json_files(left: &Path, right: &Path) -> Result<JsonCompareReport, String> {
    let left_val = read_json_file(left)?;
    let right_val = read_json_file(right)?;
    Ok(compare_json_values(&left_val, &right_val))
}

/// Compares two JSON values and returns a structured report.
#[must_use]
pub(crate) fn compare_json_values(left: &Value, right: &Value) -> JsonCompareReport {
    let mut diffs = Vec::new();
    let mut total = 0usize;
    collect_diffs("", left, right, &mut total, &mut diffs);
    JsonCompareReport {
        equal: total == 0,
        diff_count: total,
        sample_diffs: diffs,
    }
}

fn read_json_file(path: &Path) -> Result<Value, String> {
    let bytes =
        fs::read(path).map_err(|err| format!("failed to read {}: {err}", path.display()))?;
    serde_json::from_slice(&bytes)
        .map_err(|err| format!("invalid JSON in {}: {err}", path.display()))
}

fn record_diff(path: &str, detail: String, total: &mut usize, diffs: &mut Vec<JsonDiff>) {
    *total += 1;
    if diffs.len() < MAX_REPORTED_DIFFS {
        diffs.push(JsonDiff {
            path: if path.is_empty() {
                "/".to_owned()
            } else {
                path.to_owned()
            },
            detail,
        });
    }
}

fn collect_diffs(
    path: &str,
    left: &Value,
    right: &Value,
    total: &mut usize,
    diffs: &mut Vec<JsonDiff>,
) {
    match (left, right) {
        (Value::Number(a), Value::Number(b)) => {
            if !json_numbers_equal(a, b) {
                record_diff(path, format!("left={a}, right={b}"), total, diffs);
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() {
                record_diff(
                    path,
                    format!("array length left={}, right={}", a.len(), b.len()),
                    total,
                    diffs,
                );
            }
            for (idx, (x, y)) in a.iter().zip(b).enumerate() {
                let child = format!("{path}/{idx}");
                collect_diffs(&child, x, y, total, diffs);
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            let keys: BTreeSet<&str> = a.keys().chain(b.keys()).map(String::as_str).collect();
            for key in keys {
                let child = format!("{path}/{key}");
                match (a.get(key), b.get(key)) {
                    (Some(lv), Some(rv)) => collect_diffs(&child, lv, rv, total, diffs),
                    (Some(_), None) => {
                        record_diff(&child, "missing in right".to_owned(), total, diffs);
                    }
                    (None, Some(_)) => {
                        record_diff(&child, "missing in left".to_owned(), total, diffs);
                    }
                    (None, None) => {}
                }
            }
        }
        _ if left != right => {
            record_diff(path, format!("left={left}, right={right}"), total, diffs);
        }
        _ => {}
    }
}
