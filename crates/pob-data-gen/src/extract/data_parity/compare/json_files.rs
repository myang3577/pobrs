//! Compares JSON exports by value and reports the path of the first difference.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::Path;

use serde_json::value::RawValue;

use crate::assets::manifest::read_json;

type Object<'a> = BTreeMap<String, &'a RawValue>;

/// Compares two JSON files. Object key order and the spelling of equal numbers can differ.
///
/// # Errors
/// Returns an error for an unreadable or invalid file, or for the first unequal value.
pub fn compare_json(expected: &Path, actual: &Path) -> Result<(), String> {
    let expected_value: Box<RawValue> = read_json(expected)?;
    let actual_value: Box<RawValue> = read_json(actual)?;
    first_difference(expected_value.get(), actual_value.get())
        .map_err(|err| err.to_string())?
        .map_or(Ok(()), |path| {
            Err(format!(
                "{} differs from {} at {path}",
                actual.display(),
                expected.display()
            ))
        })
}

fn first_difference(expected: &str, actual: &str) -> serde_json::Result<Option<String>> {
    if expected == actual {
        return Ok(None);
    }
    match (expected.as_bytes().first(), actual.as_bytes().first()) {
        (Some(b'{'), Some(b'{')) => compare_objects(
            &serde_json::from_str::<Object<'_>>(expected)?,
            &serde_json::from_str::<Object<'_>>(actual)?,
        ),
        (Some(b'['), Some(b'[')) => compare_arrays(
            &serde_json::from_str::<Vec<&RawValue>>(expected)?,
            &serde_json::from_str::<Vec<&RawValue>>(actual)?,
        ),
        (Some(b'"'), Some(b'"'))
            if serde_json::from_str::<String>(expected)?
                == serde_json::from_str::<String>(actual)? =>
        {
            Ok(None)
        }
        _ if equal_number(expected, actual) => Ok(None),
        _ => Ok(Some(format!(" (expected {expected}, got {actual})"))),
    }
}

fn compare_objects(
    expected: &Object<'_>,
    actual: &Object<'_>,
) -> serde_json::Result<Option<String>> {
    for (key, value) in expected {
        let Some(other) = actual.get(key) else {
            return Ok(Some(format!("[{key:?}] (missing key)")));
        };
        if let Some(path) = first_difference(value.get(), other.get())? {
            return Ok(Some(format!("[{key:?}]{path}")));
        }
    }
    Ok(actual
        .keys()
        .find(|key| !expected.contains_key(*key))
        .map(|key| format!("[{key:?}] (extra key)")))
}

fn compare_arrays(
    expected: &[&RawValue],
    actual: &[&RawValue],
) -> serde_json::Result<Option<String>> {
    if expected.len() != actual.len() {
        return Ok(Some(format!(
            " (expected {} entries, got {})",
            expected.len(),
            actual.len()
        )));
    }
    for (index, (value, other)) in expected.iter().zip(actual).enumerate() {
        if let Some(path) = first_difference(value.get(), other.get())? {
            return Ok(Some(format!("[{index}]{path}")));
        }
    }
    Ok(None)
}

fn equal_number(left: &str, right: &str) -> bool {
    let is_integer = |number: &str| !number.contains(['.', 'e', 'E']);
    match (is_integer(left), is_integer(right)) {
        (true, true) => matches!((left, right), ("0", "-0") | ("-0", "0")),
        (true, false) => equal_integer(left, right),
        (false, true) => equal_integer(right, left),
        (false, false) => match (left.parse::<f64>(), right.parse::<f64>()) {
            (Ok(left), Ok(right)) => {
                left.is_finite() && left.partial_cmp(&right) == Some(Ordering::Equal)
            }
            _ => false,
        },
    }
}

fn equal_integer(integer: &str, float: &str) -> bool {
    float.parse::<f64>().is_ok_and(|value| {
        value.fract() == 0.0
            && (value == 0.0 && matches!(integer, "0" | "-0") || format!("{value:.0}") == integer)
    })
}

#[cfg(test)]
mod tests {
    use super::first_difference;

    #[test]
    fn compares_numbers_by_value_and_keys_by_name() -> serde_json::Result<()> {
        let expected = r#"{"groups":[{"x":4,"y":-1.5}],"node":7.0}"#;
        let same = r#"{"node":7,"groups":[{"y":-1.5,"x":4.0}]}"#;
        assert_eq!(first_difference(expected, same)?, None);

        let changed = r#"{"groups":[{"x":4.000000000000001,"y":-1.5}],"node":7}"#;
        assert!(
            first_difference(expected, changed)?
                .unwrap_or_default()
                .starts_with("[\"groups\"][0][\"x\"]")
        );
        assert!(first_difference("9007199254740993", "9007199254740992.0")?.is_some());
        assert_eq!(
            first_difference("7884.7999999999993", "7884.799999999999")?,
            None
        );
        Ok(())
    }
}
