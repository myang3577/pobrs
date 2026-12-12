//! The build planner files of every loadout of a build (`BuildExportPoE2.GetLoadouts` and
//! `WriteAllLoadouts`).

use std::collections::BTreeMap;

use pob_core::build_xml::BuildDocument;
use pob_data_gen::default_tree_version;
use serde::{Deserialize, Serialize};

use super::{BuildPlannerSets, BuildPlannerText, build_planner_file, build_planner_loadout_path};
use crate::{AppError, GameBundle, named_loadouts};

/// A loadout that a build planner file can hold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildPlannerLoadout {
    /// Name of the loadout without its tag, for example `Bossing`.
    pub name: String,
    /// Name of the loadout in the list of loadouts, for example `Bossing {2}`. File names use it.
    pub list_name: String,
    /// Sets of the loadout.
    pub sets: BuildPlannerSets,
}

/// A build planner file to write.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildPlannerFile {
    /// Path of the file.
    pub path: String,
    /// JSON text of the file.
    pub text: String,
}

/// The name of a loadout without the tag at its end.
fn untagged(name: &str) -> &str {
    match name.find(" {") {
        Some(at) if name.ends_with('}') => &name[..at],
        _ => name,
    }
}

/// The loadouts of a build, in the order of the list of loadouts.
#[must_use]
pub fn build_planner_loadouts(doc: &BuildDocument) -> Vec<BuildPlannerLoadout> {
    named_loadouts(doc)
        .into_iter()
        .map(|loadout| BuildPlannerLoadout {
            name: untagged(&loadout.name).to_owned(),
            sets: BuildPlannerSets {
                tree_spec: loadout.tree_spec,
                skill_set: loadout.skill_set,
                item_set: loadout.item_set,
            },
            list_name: loadout.name,
        })
        .collect()
}

/// The file of each loadout, next to `base_path`. The name of each file is `base_path` with the
/// name of the loadout and the tree version of its spec, and its build name is `text.name` with
/// the name of the loadout.
///
/// # Errors
///
/// Returns [`AppError::InvalidInput`] when the build has no loadout, or when two loadouts have
/// the same file. Returns the errors of [`build_planner_file`].
pub fn build_planner_loadout_files(
    doc: &BuildDocument,
    bundle: &GameBundle,
    text: &BuildPlannerText,
    base_path: &str,
) -> Result<Vec<BuildPlannerFile>, AppError> {
    let loadouts = build_planner_loadouts(doc);
    if loadouts.is_empty() {
        return Err(AppError::InvalidInput(
            "This build has no passive trees to export.".to_owned(),
        ));
    }
    let mut owners: BTreeMap<String, &str> = BTreeMap::new();
    let mut paths = Vec::new();
    for loadout in &loadouts {
        let index = usize::try_from(loadout.sets.tree_spec)
            .unwrap_or(0)
            .checked_sub(1);
        let version = index.and_then(|index| doc.specs.get(index)).map(|spec| {
            spec.tree_version
                .as_deref()
                .unwrap_or(default_tree_version(doc.game))
        });
        let path = build_planner_loadout_path(base_path, &loadout.list_name, version);
        if let Some(owner) = owners.insert(path.to_ascii_lowercase(), &loadout.name) {
            let file = path.rsplit(['/', '\\']).next().unwrap_or(&path);
            return Err(AppError::InvalidInput(format!(
                "Loadouts '{owner}' and '{}' export to the same file: {file}",
                loadout.name
            )));
        }
        paths.push(path);
    }
    loadouts
        .iter()
        .zip(paths)
        .map(|(loadout, path)| {
            let text = BuildPlannerText {
                name: format!("{} - {}", text.name, loadout.name),
                ..text.clone()
            };
            Ok(BuildPlannerFile {
                text: build_planner_file(doc, bundle, &text, loadout.sets)?,
                path,
            })
        })
        .collect()
}
