//! Input accepted by the in-game planner, including shorthand entries that only give an id.

use serde_json::Value;

use crate::BuildError;

/// The members that hold the content of a planner file.
const CONTENT: [&str; 3] = ["passives", "skills", "inventory_slots"];

/// The most files of one build. A guide has about ten.
const MAX_FILES: usize = 100;

/// Whether `text` is JSON, so that it can be a planner file and not a share code or XML.
pub(crate) fn is_json(text: &str) -> bool {
    text.trim_start_matches('\u{feff}')
        .trim_start()
        .starts_with(['{', '['])
}

/// Reads one planner file, or a JSON array of the planner files of one build.
pub(super) fn parse_files(text: &str) -> Result<Vec<Value>, BuildError> {
    let value = parse_json(text)?;
    let files = match value {
        Value::Array(files) => files,
        file => vec![file],
    };
    if files.len() > MAX_FILES {
        return Err(BuildError::InvalidInput(format!(
            "Invalid .build file: more than {MAX_FILES} loadouts"
        )));
    }
    let has_content = |file: &Value| CONTENT.iter().any(|&member| file[member].is_array());
    if files.is_empty() || !files.iter().all(has_content) {
        return Err(BuildError::InvalidInput(
            "Invalid .build file: no passives, skills, or items".to_owned(),
        ));
    }
    Ok(files)
}

fn parse_json(text: &str) -> Result<Value, BuildError> {
    serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|err| BuildError::InvalidInput(format!("Invalid .build file: {err}")))
}

pub(super) fn parse(text: &str) -> Result<Value, BuildError> {
    let file = parse_json(text)?;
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

/// Text without the color and style markup of the game.
pub(super) fn strip_markup(mut note: &str) -> String {
    let mut text = String::new();
    while let Some((before, from_tag)) = note.split_once('<') {
        text.push_str(before);
        if let Some((tag, rest)) = from_tag.split_once(">{")
            && !tag.contains(['<', '>', '{', '}'])
        {
            note = rest;
        } else {
            text.push('<');
            note = from_tag;
        }
    }
    text.push_str(note);
    text.retain(|ch| !matches!(ch, '\r' | '{' | '}'));
    text
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{final_entries, id, is_json, parse, parse_files};

    #[test]
    fn reads_one_file_or_the_files_of_one_build() {
        let count = |text: &str| parse_files(text).map(|files| files.len()).ok();
        assert_eq!(count(r#"{"passives": []}"#), Some(1));
        assert_eq!(
            count("\u{feff}[{\"skills\": []}, {\"passives\": []}]"),
            Some(2)
        );
        for text in ["[]", "{", r#"{"name": "A"}"#, r#"[{"skills": []}, 1]"#] {
            assert_eq!(count(text), None, "{text}");
        }
        let many = |count: usize| json!(vec![json!({"skills": []}); count]).to_string();
        assert_eq!(count(&many(100)), Some(100));
        assert_eq!(count(&many(101)), None);
        assert!(is_json(" \n{"));
        assert!(!is_json("eNrt"));
        assert!(!is_json("<PathOfBuilding2/>"));
    }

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
