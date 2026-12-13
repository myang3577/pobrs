//! Check that a build keeps its data when `pobrs` loads and saves it.

mod normalize;
#[cfg(test)]
mod tests;
mod upstream_save;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use pob_app::{GameBundle, convert_legacy_formats, export_xml};
use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::game_data::GameDataBundle;

use normalize::{Normal, normalize};
pub(super) use upstream_save::check_upstream_save;

/// Elements that a save writes also when the file has none, by name: the URL of each spec, and the
/// state of the Calcs tab and of the tree view, which have the defaults of upstream.
const ADDED_BY_SAVE: &[&str] = &["URL", "Calcs", "TreeView"];

/// Number of differences in an error message.
const SHOWN_DIFFERENCES: usize = 5;

/// Loads and saves a build file and compares the two files.
///
/// # Errors
///
/// Returns the differences, or a message if the build cannot be read.
pub(super) fn check_build(build_path: &Path, bundle: &GameBundle) -> Result<(), String> {
    let xml = fs::read_to_string(build_path).map_err(|e| e.to_string())?;
    let mut doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
    convert_legacy_formats(&mut doc, bundle);
    let saved = export_xml(&doc, Some(bundle), Ok(None));
    let differences = differences(doc.game, Some(&bundle.data), &xml, &saved)?;
    if differences.is_empty() {
        return Ok(());
    }
    let shown = &differences[..differences.len().min(SHOWN_DIFFERENCES)];
    Err(format!(
        "a load and save changes {} values: {}",
        differences.len(),
        shown.join("; ")
    ))
}

/// Lists the data that differs between a build file and the file that a save of it writes.
fn differences(
    game: Game,
    data: Option<&GameDataBundle>,
    loaded: &str,
    saved: &str,
) -> Result<Vec<String>, String> {
    let read = |xml: &str, data: Option<&GameDataBundle>| -> Result<Normal, String> {
        let doc = roxmltree::Document::parse(xml).map_err(|e| e.to_string())?;
        Ok(normalize(game, data, "", doc.root_element()))
    };
    let mut out = Vec::new();
    compare("", &read(loaded, data)?, &read(saved, None)?, &mut out);
    Ok(out)
}

/// Adds the differences between two elements at `path`.
fn compare(path: &str, loaded: &Normal, saved: &Normal, out: &mut Vec<String>) {
    for name in keys(&loaded.attributes, &saved.attributes) {
        let (before, after) = (loaded.attributes.get(name), saved.attributes.get(name));
        if before != after {
            out.push(format!("{path}@{name} is {before:?}, saved {after:?}"));
        }
    }
    if loaded.text != saved.text {
        let (before, after) = (&loaded.text, &saved.text);
        out.push(format!("{path} text is {before:?}, saved {after:?}"));
    }
    for name in keys(&loaded.children, &saved.children) {
        let path = if path.is_empty() {
            name.clone()
        } else {
            format!("{path}/{name}")
        };
        let before = loaded.children.get(name).map_or(&[][..], Vec::as_slice);
        let after = saved.children.get(name).map_or(&[][..], Vec::as_slice);
        if before.is_empty() && ADDED_BY_SAVE.contains(&name.as_str()) {
            continue;
        }
        let counts = (before.len(), after.len());
        if counts.0 != counts.1 {
            out.push(format!(
                "{path} has {} elements, saved {}",
                counts.0, counts.1
            ));
        }
        for (index, (before, after)) in before.iter().zip(after).enumerate() {
            compare(&format!("{path}[{}]", index + 1), before, after, out);
        }
    }
}

/// The keys of both maps in order.
fn keys<'a, T>(a: &'a BTreeMap<String, T>, b: &'a BTreeMap<String, T>) -> BTreeSet<&'a String> {
    a.keys().chain(b.keys()).collect()
}
