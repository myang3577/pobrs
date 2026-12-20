//! Rejects duplicate object keys before the stat map is decoded or copied into the bundle.

use std::collections::BTreeMap;
use std::fmt;

use serde::de::{self, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::value::RawValue;

pub(super) struct UniqueObject(pub(super) BTreeMap<String, Box<RawValue>>);

impl<'de> Deserialize<'de> for UniqueObject {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(ObjectVisitor)
    }
}

struct ObjectVisitor;

impl<'de> Visitor<'de> for ObjectVisitor {
    type Value = UniqueObject;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON object with unique keys")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut entries = BTreeMap::new();
        while let Some(key) = map.next_key::<String>()? {
            if entries.contains_key(&key) {
                return Err(de::Error::custom(format!("duplicate key {key:?}")));
            }
            let value = map
                .next_value()
                .map_err(|err| de::Error::custom(format!("key {key:?}: {err}")))?;
            entries.insert(key, value);
        }
        Ok(UniqueObject(entries))
    }
}

impl UniqueObject {
    pub(super) fn check_nested(value: &RawValue, depth: usize) -> Result<(), String> {
        if depth >= 128 {
            return Err("JSON nesting exceeds 128 levels".to_owned());
        }
        let text = value.get();
        if text.starts_with('{') {
            let Self(fields) = serde_json::from_str(text).map_err(|err| err.to_string())?;
            for (key, field) in fields {
                Self::check_nested(&field, depth + 1)
                    .map_err(|err| format!("field {key:?}: {err}"))?;
            }
        } else if text.starts_with('[') {
            let items: Vec<&RawValue> =
                serde_json::from_str(text).map_err(|err| err.to_string())?;
            for (index, item) in items.into_iter().enumerate() {
                Self::check_nested(item, depth + 1)
                    .map_err(|err| format!("index {index}: {err}"))?;
            }
        }
        Ok(())
    }
}
