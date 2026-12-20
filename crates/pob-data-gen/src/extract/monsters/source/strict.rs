//! Strict JSON reading for hand-edited `data-src` files.

use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::path::Path;

use serde::de::{DeserializeOwned, DeserializeSeed, Error as _, MapAccess, SeqAccess, Visitor};
use serde_json::Value;

/// Reads a `data-src` file as JSON. A duplicate object key anywhere in the file is an error,
/// because `serde_json` otherwise keeps only the last value.
pub(super) fn read_file(path: &Path) -> Result<Value, String> {
    let bytes =
        fs::read(path).map_err(|err| format!("failed to read {}: {err}", path.display()))?;
    parse_bytes(path, &bytes)
}

/// Parses the contents of the `data-src` file `path`. See [`read_file`].
pub(in crate::extract::monsters) fn parse_bytes(
    path: &Path,
    bytes: &[u8],
) -> Result<Value, String> {
    let invalid = |err: serde_json::Error| format!("invalid JSON in {}: {err}", path.display());
    let mut de = serde_json::Deserializer::from_slice(bytes);
    UniqueKeys { at: "" }
        .deserialize(&mut de)
        .map_err(invalid)?;
    de.end().map_err(invalid)?;
    serde_json::from_slice(bytes).map_err(invalid)
}

/// Deserializes one entry of the `data-src` file `path`. `entry` names the entry in errors.
pub(super) fn parse_entry<T: DeserializeOwned>(
    path: &Path,
    entry: &str,
    value: Value,
) -> Result<T, String> {
    serde_json::from_value(value).map_err(|err| entry_error(path, entry, &err))
}

/// Formats an error for one entry of the `data-src` file `path`.
pub(super) fn entry_error(path: &Path, entry: &str, message: &dyn fmt::Display) -> String {
    format!("{}: {entry}: {message}", path.display())
}

/// Records `id` for the duplicate check of one file.
pub(super) fn insert_unique<'a>(
    seen: &mut HashSet<&'a str>,
    id: &'a str,
    path: &Path,
    entry: &str,
) -> Result<(), String> {
    if seen.insert(id) {
        Ok(())
    } else {
        Err(entry_error(path, entry, &format!("duplicate id '{id}'")))
    }
}

/// Visits a JSON value and fails on the first object with a duplicate key.
struct UniqueKeys<'a> {
    at: &'a str,
}

impl<'de> DeserializeSeed<'de> for UniqueKeys<'_> {
    type Value = ();

    fn deserialize<D: serde::Deserializer<'de>>(self, de: D) -> Result<(), D::Error> {
        de.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for UniqueKeys<'_> {
    type Value = ();

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON value")
    }

    fn visit_bool<E>(self, _: bool) -> Result<(), E> {
        Ok(())
    }

    fn visit_i64<E>(self, _: i64) -> Result<(), E> {
        Ok(())
    }

    fn visit_u64<E>(self, _: u64) -> Result<(), E> {
        Ok(())
    }

    fn visit_f64<E>(self, _: f64) -> Result<(), E> {
        Ok(())
    }

    fn visit_str<E>(self, _: &str) -> Result<(), E> {
        Ok(())
    }

    fn visit_unit<E>(self) -> Result<(), E> {
        Ok(())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        let mut index = 0_usize;
        loop {
            let at = format!("{}[{index}]", self.at);
            if seq.next_element_seed(UniqueKeys { at: &at })?.is_none() {
                return Ok(());
            }
            index += 1;
        }
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        let mut seen = HashSet::new();
        while let Some(key) = map.next_key::<String>()? {
            let at = if self.at.is_empty() {
                key.clone()
            } else {
                format!("{}.{key}", self.at)
            };
            if !seen.insert(key) {
                return Err(A::Error::custom(format!("duplicate key `{at}`")));
            }
            map.next_value_seed(UniqueKeys { at: &at })?;
        }
        Ok(())
    }
}
