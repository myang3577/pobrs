//! A stat as JSON, which has no numbers for infinity.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A finite number, or the text `inf` or `-inf`.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum StatValue {
    Finite(f64),
    Infinite(String),
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "Serde passes a reference to the field."
)]
pub(super) fn serialize<S: Serializer>(value: &f64, serializer: S) -> Result<S::Ok, S::Error> {
    let value = if value.is_finite() {
        StatValue::Finite(*value)
    } else {
        StatValue::Infinite(value.to_string())
    };
    value.serialize(serializer)
}

pub(super) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f64, D::Error> {
    match StatValue::deserialize(deserializer)? {
        StatValue::Finite(value) => Ok(value),
        StatValue::Infinite(text) => text.parse().map_err(serde::de::Error::custom),
    }
}
