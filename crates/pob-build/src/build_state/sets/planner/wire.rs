//! Input accepted by the in-game planner, including shorthand entries that only give an id.

use serde_json::Value;

use crate::BuildError;

pub(super) fn parse(text: &str) -> Result<Value, BuildError> {
    let file: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|err| BuildError::InvalidInput(format!("Invalid .build file: {err}")))?;
    if !file.is_object() {
        return Err(BuildError::InvalidInput(
            "Invalid .build file: expected a JSON object".to_owned(),
        ));
    }
    Ok(file)
}

fn end_level(entry: &Value) -> Option<u64> {
    entry["level_interval"].get(1).and_then(|end| {
        end.as_u64()
            .or_else(|| end.as_str().and_then(|text| text.parse().ok()))
    })
}

pub(super) fn final_entries(list: &Value) -> impl Iterator<Item = &Value> {
    let entries = list.as_array().map_or(&[][..], Vec::as_slice);
    let level = entries.iter().filter_map(end_level).max().unwrap_or(0);
    entries
        .iter()
        .filter(move |entry| end_level(entry).is_none_or(|end| end >= level))
        .filter(|entry| entry.is_string() || entry.is_object())
}

pub(super) fn id(entry: &Value) -> Option<&str> {
    entry.as_str().or_else(|| entry["id"].as_str())
}

pub(super) fn title(file: &Value) -> Option<String> {
    file["name"]
        .as_str()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{final_entries, id, parse};

    #[test]
    fn imports_shorthand_and_entries_present_at_the_last_level() {
        let entries = json!([
            "always",
            {"id": "early", "level_interval": [1, 30]},
            {"id": "late", "level_interval": [30, 80]},
            {"id": "open", "level_interval": [35, null]},
        ]);
        assert_eq!(
            final_entries(&entries).filter_map(id).collect::<Vec<_>>(),
            ["always", "late", "open"]
        );
        assert!(parse("[]").is_err());
        assert!(parse("{").is_err());
    }
}
