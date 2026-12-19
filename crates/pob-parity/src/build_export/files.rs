//! The files that `tools/parity/build-export/capture.lua` writes for one build, and their
//! comparison with those of `pobrs`.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use pob_build::{
    BuildPlannerSets, BuildPlannerText, GameData, build_planner_file,
    build_planner_generated_item_text, build_planner_loadout_files,
};
use pob_core::build_xml::BuildDocument;
use pob_data_gen::default_tree_version;
use serde_json::Value;

/// One file (or the loadout file list) that differs from upstream.
pub(super) struct FileDifference {
    /// Relative path inside the case directory (`selected.build`, `active.build`,
    /// `loadouts/<name>`, or `loadouts`).
    pub(super) file: String,
    /// Summary of how `pobrs` differs from upstream.
    pub(super) detail: String,
}

/// The comparison of the files of one build.
pub(super) struct CaseFiles {
    /// Files that were compared.
    pub(super) compared: usize,
    /// Files that differ from upstream.
    pub(super) differences: Vec<FileDifference>,
}

/// The JSON of a file with its passives and item slots sorted. Upstream lists them in hash order.
fn normalized(text: &str) -> Result<Value, serde_json::Error> {
    let mut value: Value = serde_json::from_str(text)?;
    value.sort_all_objects();
    for key in ["passives", "inventory_slots"] {
        if let Some(entries) = value[key].as_array_mut() {
            entries.sort_by_key(ToString::to_string);
        }
    }
    Ok(value)
}

fn sorted_lines(text: &str) -> Vec<&str> {
    let mut lines: Vec<&str> = text.lines().collect();
    lines.sort_unstable();
    lines
}

/// Entries shown of a list that differs.
const SHOWN_ENTRIES: usize = 3;
/// Characters shown of one entry.
const SHOWN_CHARS: usize = 120;

/// The entries of the list `ours` that `theirs` does not have, as JSON text.
fn only_in<'a>(ours: &'a [Value], theirs: &[Value]) -> Vec<&'a Value> {
    ours.iter()
        .filter(|entry| !theirs.contains(entry))
        .collect()
}

fn listed(entries: &[&Value]) -> String {
    let shown: Vec<String> = entries
        .iter()
        .take(SHOWN_ENTRIES)
        .map(|entry| {
            let text = entry.to_string();
            match text.char_indices().nth(SHOWN_CHARS) {
                Some((end, _)) => format!("{}...", &text[..end]),
                None => text,
            }
        })
        .collect();
    let more = entries.len().saturating_sub(SHOWN_ENTRIES);
    if more == 0 {
        shown.join(", ")
    } else {
        format!("{}, and {more} more", shown.join(", "))
    }
}

/// How the value of `key` differs: for a list, the entries that only one side has.
fn key_difference(key: &str, ours: &Value, theirs: &Value) -> String {
    let (Some(ours), Some(theirs)) = (ours[key].as_array(), theirs[key].as_array()) else {
        return format!("{key}: pobrs {}, upstream {}", ours[key], theirs[key]);
    };
    let (extra, missing) = (only_in(ours, theirs), only_in(theirs, ours));
    if extra.is_empty() && missing.is_empty() {
        return format!("{key}: the order of entries");
    }
    format!(
        "{key}: only pobrs [{}], only upstream [{}]",
        listed(&extra),
        listed(&missing)
    )
}

/// Why `ours` is not the file of upstream: how the top-level values differ, or the text format.
/// `Ok(None)` when it is the same, and `Err` when either side is invalid JSON.
fn difference(ours: &str, theirs: &str) -> Result<Option<String>, String> {
    let ours_value =
        normalized(ours).map_err(|err| format!("invalid pobrs planner JSON: {err}"))?;
    let theirs_value =
        normalized(theirs).map_err(|err| format!("invalid upstream planner JSON: {err}"))?;
    if ours_value != theirs_value {
        let empty = serde_json::Map::new();
        let ours_keys = ours_value.as_object().unwrap_or(&empty);
        let theirs_keys = theirs_value.as_object().unwrap_or(&empty);
        let keys: BTreeSet<&String> = ours_keys.keys().chain(theirs_keys.keys()).collect();
        let differences: Vec<String> = keys
            .into_iter()
            .filter(|key| ours_keys.get(*key) != theirs_keys.get(*key))
            .map(|key| key_difference(key, &ours_value, &theirs_value))
            .collect();
        return Ok(Some(differences.join("; ")));
    }
    // The same content with other orders of keys or other spaces has other lines.
    Ok((sorted_lines(ours) != sorted_lines(theirs))
        .then(|| "differs in the text format".to_owned()))
}

/// The texts of the Import/Export tab after a load: the placeholders, and the setting of the
/// build.
fn tab_text(doc: &BuildDocument) -> BuildPlannerText {
    BuildPlannerText {
        name: "Unnamed Build".to_owned(),
        author: "Author".to_owned(),
        description: String::new(),
        generated_item_text: build_planner_generated_item_text(doc),
    }
}

/// The sets that the tab selects after a load: the first of each kind.
fn first_sets(doc: &BuildDocument) -> BuildPlannerSets {
    BuildPlannerSets {
        tree_spec: 1,
        skill_set: doc.skill_sets.first().map_or(1, |set| set.id),
        item_set: doc.item_sets.first().map_or(1, |set| set.id),
    }
}

/// The texts and sets of `active.build`.
fn active(doc: &BuildDocument) -> (BuildPlannerText, BuildPlannerSets) {
    let text = BuildPlannerText {
        name: "Active Sets".to_owned(),
        author: "Exile".to_owned(),
        description: "First line\n{Second} line".to_owned(),
        generated_item_text: true,
    };
    let sets = BuildPlannerSets {
        tree_spec: doc.active_spec,
        skill_set: doc.active_skill_set,
        item_set: doc.active_item_set,
    };
    (text, sets)
}

/// The names of the loadout files of upstream. Git keeps no empty directory.
fn upstream_loadouts(dir: &Path) -> Result<Vec<String>, String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Ok(Vec::new());
    };
    let mut names = entries
        .map(|entry| entry.map(|e| e.file_name().to_string_lossy().into_owned()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| format!("{}: {err}", dir.display()))?;
    names.sort();
    Ok(names)
}

/// The loadout files of `pobrs` next to the path that the tab shows after a load, by name.
fn our_loadouts(doc: &BuildDocument, game_data: &GameData) -> Vec<(String, String)> {
    let version = doc
        .specs
        .first()
        .and_then(|spec| spec.tree_version.as_deref())
        .unwrap_or(default_tree_version(doc.game))
        .replace('_', ".");
    let base = format!("/x/Unnamed Build [{version}].build");
    // A build without loadouts has no files, as upstream writes none.
    let Ok(files) = build_planner_loadout_files(doc, game_data, &tab_text(doc), &base) else {
        return Vec::new();
    };
    let mut files: Vec<(String, String)> = files
        .into_iter()
        .map(|file| (file.path.trim_start_matches("/x/").to_owned(), file.text))
        .collect();
    files.sort();
    files
}

/// Compares the files of `pobrs` for `doc` with those of upstream in `dir`.
///
/// # Errors
///
/// Returns a message when a file of upstream cannot be read or the export fails.
pub(super) fn compare_case(
    doc: &BuildDocument,
    game_data: &GameData,
    dir: &Path,
) -> Result<CaseFiles, String> {
    let read = |name: &str| {
        let path = dir.join(name);
        fs::read_to_string(&path).map_err(|err| format!("{}: {err}", path.display()))
    };
    let export = |text: &BuildPlannerText, sets| {
        build_planner_file(doc, game_data, text, sets).map_err(|err| err.to_string())
    };
    let (active_text, active_sets) = active(doc);
    let mut files = vec![
        (
            "selected.build".to_owned(),
            export(&tab_text(doc), first_sets(doc))?,
        ),
        (
            "active.build".to_owned(),
            export(&active_text, active_sets)?,
        ),
    ];
    let loadouts = our_loadouts(doc, game_data);
    let names: Vec<&str> = loadouts.iter().map(|(name, _)| name.as_str()).collect();
    let upstream_names = upstream_loadouts(&dir.join("loadouts"))?;
    let mut differences = Vec::new();
    if names == upstream_names {
        let loadouts = loadouts.into_iter();
        files.extend(loadouts.map(|(name, text)| (format!("loadouts/{name}"), text)));
    } else {
        differences.push(FileDifference {
            file: "loadouts".to_owned(),
            detail: format!(
                "pobrs writes [{}], upstream writes [{}]",
                names.join(", "),
                upstream_names.join(", ")
            ),
        });
    }
    for (name, ours) in &files {
        let theirs = read(name)?;
        if let Some(reason) = difference(ours, &theirs).map_err(|err| format!("{name}: {err}"))? {
            differences.push(FileDifference {
                file: name.clone(),
                detail: reason,
            });
        }
    }
    Ok(CaseFiles {
        compared: files.len(),
        differences,
    })
}

#[cfg(test)]
mod tests {
    use super::difference;

    #[test]
    fn invalid_json_on_either_side_is_an_error() {
        let valid = r#"{"name": "Active Sets"}"#;
        let ours_err = difference("{not json", valid).err();
        assert!(
            ours_err.is_some_and(|e| e.contains("invalid pobrs planner JSON")),
            "expected error for invalid pobrs JSON"
        );
        let theirs_err = difference(valid, "{not json").err();
        assert!(
            theirs_err.is_some_and(|e| e.contains("invalid upstream planner JSON")),
            "expected error for invalid upstream JSON"
        );
    }
}
