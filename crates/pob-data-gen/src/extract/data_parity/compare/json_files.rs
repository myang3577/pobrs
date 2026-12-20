//! Compares JSON exports by value and reports the path of the first difference.

use std::path::Path;

use serde_json::{Number, Value};

use crate::assets::manifest::read_json;

/// Compares two JSON files. Object key order and the spelling of equal numbers can differ.
///
/// # Errors
/// Returns an error for an unreadable or invalid file, or for the first unequal value.
pub fn compare_json(expected: &Path, actual: &Path) -> Result<(), String> {
    let expected_value: Value = read_json(expected)?;
    let actual_value: Value = read_json(actual)?;
    first_difference(&expected_value, &actual_value).map_or(Ok(()), |path| {
        Err(format!(
            "{} differs from {} at {path}",
            actual.display(),
            expected.display()
        ))
    })
}

fn first_difference(expected: &Value, actual: &Value) -> Option<String> {
    match (expected, actual) {
        (Value::Object(expected), Value::Object(actual)) => {
            for (key, value) in expected {
                let Some(other) = actual.get(key) else {
                    return Some(format!("[{key:?}] (missing key)"));
                };
                if let Some(path) = first_difference(value, other) {
                    return Some(format!("[{key:?}]{path}"));
                }
            }
            actual
                .keys()
                .find(|key| !expected.contains_key(*key))
                .map(|key| format!("[{key:?}] (extra key)"))
        }
        (Value::Array(expected), Value::Array(actual)) => {
            if expected.len() != actual.len() {
                return Some(format!(
                    " (expected {} entries, got {})",
                    expected.len(),
                    actual.len()
                ));
            }
            expected
                .iter()
                .zip(actual)
                .enumerate()
                .find_map(|(index, (value, other))| {
                    first_difference(value, other).map(|path| format!("[{index}]{path}"))
                })
        }
        (Value::Number(expected), Value::Number(actual)) if equal_number(expected, actual) => None,
        _ if expected == actual => None,
        _ => Some(format!(" (expected {expected}, got {actual})")),
    }
}

fn equal_number(left: &Number, right: &Number) -> bool {
    if left == right {
        return true;
    }
    let (integer, float) = match (left.is_f64(), right.is_f64()) {
        (false, true) => (left, right),
        (true, false) => (right, left),
        _ => return false,
    };
    float.as_f64().is_some_and(|value| {
        value.fract() == 0.0
            && (value == 0.0 && integer.as_u64() == Some(0)
                || format!("{value:.0}") == integer.to_string())
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::first_difference;

    #[test]
    fn compares_numbers_by_value_and_keys_by_name() {
        let expected = json!({"groups":[{"x": 4, "y": -1.5}], "node": 7.0});
        let same = json!({"node": 7, "groups":[{"y": -1.5, "x": 4.0}]});
        assert_eq!(first_difference(&expected, &same), None);

        let changed = json!({"groups":[{"x": 4.000_000_000_000_001, "y": -1.5}], "node": 7});
        assert!(
            first_difference(&expected, &changed)
                .unwrap_or_default()
                .starts_with("[\"groups\"][0][\"x\"]")
        );

        let large = json!(9_007_199_254_740_993_u64);
        let rounded = json!(9_007_199_254_740_992.0);
        assert!(first_difference(&large, &rounded).is_some());
    }
}
