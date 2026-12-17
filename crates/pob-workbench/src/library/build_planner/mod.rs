//! Build planner files of `PoE` 2 (`.build`) and the notes that they contain.

pub(crate) mod notes;

use std::path::Path;

use pob_app::{
    BuildPlannerFile, BuildPlannerSets, BuildPlannerText, build_planner_display_path,
    build_planner_path,
};
use pob_data_gen::default_tree_version;
use serde::Serialize;

use crate::settings::store::write_atomic;
use crate::{Workbench, WorkbenchError};

/// A written file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WrittenFile {
    /// Full path of the file.
    pub path: String,
    /// Path with the directory of the game shortened, as the tab shows it.
    pub display_path: String,
}

/// Result of an export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BuildPlannerWrite {
    /// Nothing was written, because these files exist and the export does not overwrite.
    Existing {
        /// Files affected by this export.
        files: Vec<WrittenFile>,
    },
    /// The written files, and a message for each file that could not be written.
    Written {
        /// Files affected by this export.
        files: Vec<WrittenFile>,
        /// Messages for files that could not be written.
        errors: Vec<String>,
    },
}

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

fn write(path: &str, text: &str) -> std::io::Result<()> {
    let path = Path::new(path);
    // Best effort, as upstream: a missing directory makes the write fail.
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        let _ignored = std::fs::create_dir_all(parent);
    }
    write_atomic(path, text.as_bytes())
}

/// Writes `files`, or lists those that exist when `overwrite` is false.
fn write_files(files: &[BuildPlannerFile], overwrite: bool, dir: &str) -> BuildPlannerWrite {
    let shown = |path: &str| WrittenFile {
        path: path.to_owned(),
        display_path: build_planner_display_path(path, dir),
    };
    let existing: Vec<_> = files
        .iter()
        .filter(|file| Path::new(&file.path).exists())
        .map(|file| shown(&file.path))
        .collect();
    if !overwrite && !existing.is_empty() {
        return BuildPlannerWrite::Existing { files: existing };
    }
    let mut written = Vec::new();
    let mut errors = Vec::new();
    for file in files {
        match write(&file.path, &file.text) {
            Ok(()) => written.push(shown(&file.path)),
            Err(_) => errors.push(format!(
                "{}: Couldn't open the file for writing.",
                file_name(&file.path)
            )),
        }
    }
    BuildPlannerWrite::Written {
        files: written,
        errors,
    }
}

impl Workbench {
    /// Uses the tree version of the spec at one-based position `tree_spec` in the file name.
    /// Uses the directory of `current` when supplied and the game directory otherwise.
    ///
    /// # Errors
    ///
    /// Returns an error if the session cannot be read or a required file cannot be written.
    pub fn build_planner_file_path(
        &self,
        dir: &str,
        name: &str,
        tree_spec: u32,
        current: Option<&str>,
    ) -> Result<String, WorkbenchError> {
        let app_state = self.lock()?;
        let index = usize::try_from(tree_spec)
            .ok()
            .and_then(|n| n.checked_sub(1));
        let version = app_state.active_build().and_then(|doc| {
            let spec = doc.specs.get(index?)?;
            let version = spec.tree_version.as_deref();
            Some(version.unwrap_or(default_tree_version(doc.game)).to_owned())
        });
        Ok(build_planner_path(name, version.as_deref(), current, dir))
    }

    /// Writes the build planner file of `sets` of the active build to `path`.
    ///
    /// # Errors
    ///
    /// Returns an error if the session cannot be read or a required file cannot be written.
    pub fn export_build_planner_file(
        &self,
        dir: &str,
        path: String,
        text: &BuildPlannerText,
        sets: BuildPlannerSets,
        overwrite: bool,
    ) -> Result<BuildPlannerWrite, WorkbenchError> {
        let file = self.lock()?.build_planner_file(text, sets)?;
        let files = [BuildPlannerFile { path, text: file }];
        match write_files(&files, overwrite, dir) {
            BuildPlannerWrite::Written { errors, .. } if !errors.is_empty() => {
                Err(WorkbenchError::PlannerWrite(errors.join("\n")))
            }
            result => Ok(result),
        }
    }

    /// Writes the build planner file of each loadout of the active build next to `path`.
    ///
    /// # Errors
    ///
    /// Returns an error if the session cannot be read or a required file cannot be written.
    pub fn export_build_planner_loadouts(
        &self,
        dir: &str,
        path: &str,
        text: &BuildPlannerText,
        overwrite: bool,
    ) -> Result<BuildPlannerWrite, WorkbenchError> {
        let files = self.lock()?.build_planner_loadout_files(text, path);
        Ok(match files {
            Ok(files) => write_files(&files, overwrite, dir),
            Err(err) => BuildPlannerWrite::Written {
                files: Vec::new(),
                errors: vec![err.to_string()],
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_files_stop_an_export_that_does_not_overwrite()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!("pobrs-build-planner-{}", std::process::id()));
        let path = dir.join("a.build").to_string_lossy().into_owned();
        let files = [BuildPlannerFile {
            path: path.clone(),
            text: "{}".to_owned(),
        }];
        let first = write_files(&files, false, "/none/");
        assert!(
            matches!(&first, BuildPlannerWrite::Written { files, errors }
            if files.len() == 1 && errors.is_empty())
        );
        let second = write_files(&files, false, "/none/");
        assert!(matches!(&second, BuildPlannerWrite::Existing { files } if files[0].path == path));
        let third = write_files(&files, true, "/none/");
        assert!(matches!(third, BuildPlannerWrite::Written { .. }));
        std::fs::remove_dir_all(&dir)?;
        Ok(())
    }
}
