//! Compare generated JSON with a reference file, independent of object key order.

use std::fs;

use serde_json::{Number, Value, json};

/// Compare two JSON files and report the first differing value.
///
/// # Errors
///
/// Returns an error if either file cannot be read or parsed, or if their values differ.
pub fn compare_json_files(left: &str, right: &str) -> Result<Value, String> {
    let read = |path| {
        let bytes = fs::read(path).map_err(|err| format!("failed to read {path}: {err}"))?;
        serde_json::from_slice(&bytes).map_err(|err| format!("invalid JSON in {path}: {err}"))
    };
    if let Some(path) = difference(&read(left)?, &read(right)?) {
        return Err(format!("{left} differs from {right} at ${path}"));
    }
    Ok(json!({"equal": true, "left": left, "right": right}))
}

/// Return the JSON Pointer to the first difference.
fn difference(left: &Value, right: &Value) -> Option<String> {
    match (left, right) {
        (Value::Object(left), Value::Object(right)) => {
            for (key, value) in left {
                let path = match right.get(key) {
                    Some(other) => difference(value, other),
                    None => Some(String::new()),
                };
                if let Some(path) = path {
                    return Some(format!(
                        "/{}{path}",
                        key.replace('~', "~0").replace('/', "~1")
                    ));
                }
            }
            right
                .keys()
                .find(|key| !left.contains_key(*key))
                .map(|key| format!("/{}", key.replace('~', "~0").replace('/', "~1")))
        }
        (Value::Array(left), Value::Array(right)) => {
            for (index, (value, other)) in left.iter().zip(right).enumerate() {
                if let Some(path) = difference(value, other) {
                    return Some(format!("/{index}{path}"));
                }
            }
            (left.len() != right.len()).then(|| format!("/{}", left.len().min(right.len())))
        }
        (Value::Number(left), Value::Number(right)) if equal_numbers(left, right) => None,
        _ => (left != right).then(String::new),
    }
}

fn equal_numbers(left: &Number, right: &Number) -> bool {
    if left == right {
        return true;
    }
    let (float, integer) = match (left.is_f64(), right.is_f64()) {
        (true, false) => (left, right),
        (false, true) => (right, left),
        _ => return false,
    };
    // Preserve integer precision when only one representation is a float.
    float.as_f64().is_some_and(|value| {
        value.fract() == 0.0
            && (value == 0.0 && integer.as_i64() == Some(0)
                || format!("{value:.0}") == integer.to_string())
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::difference;

    #[test]
    fn compares_json_values_and_reports_missing_keys() {
        assert_eq!(
            difference(&json!({"a": [1, true]}), &json!({"a": [1.0, true]})),
            None
        );
        assert_eq!(
            difference(&json!({"a/b": null}), &json!({})),
            Some("/a~1b".to_owned())
        );
        assert_eq!(
            difference(
                &json!(9_007_199_254_740_993_u64),
                &json!(9_007_199_254_740_992.0)
            ),
            Some(String::new())
        );
    }
}
