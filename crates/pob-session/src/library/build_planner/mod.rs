//! Build planner files of `PoE` 2 (`.build`) and the notes that they contain.

mod notes;

use std::io;
use std::path::{Path, PathBuf};

use pob_build::{BuildPlannerFile, BuildPlannerSets, BuildPlannerText, build_planner_path};
use pob_data_gen::default_tree_version;

use crate::settings::store::{write_atomic, write_atomic_new};
use crate::{BuildSession, SessionError};

/// Which build planner files an export writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlannerExportKind {
    /// One file with these sets.
    Sets(BuildPlannerSets),
    /// One file for each loadout.
    Loadouts,
}

/// Result of a write of build planner files.
#[derive(Debug)]
pub enum BuildPlannerWrite {
    /// Nothing was written, because the folder does not exist.
    NoFolder,
    /// Nothing was written, because these files exist and the user did not approve them.
    Existing(Vec<String>),
    /// The files were written, except for the files of the errors.
    Written {
        /// Paths of the written files.
        files: Vec<String>,
        /// The files that could not be written.
        errors: Vec<BuildPlannerWriteError>,
    },
}

/// A failure to write a build planner file.
#[derive(Debug, thiserror::Error)]
#[error("failed to write {}: {source}", path.display())]
pub struct BuildPlannerWriteError {
    /// Path of the target file.
    pub path: PathBuf,
    /// File system error.
    #[source]
    pub source: io::Error,
}

/// A snapshot of the files of one export, so that an answer of the user writes the files that the
/// question named.
#[derive(Debug)]
pub struct PlannerExport {
    folder: PathBuf,
    files: Vec<BuildPlannerFile>,
}

impl PlannerExport {
    /// The folder that the files go to.
    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Writes the files. It replaces only existing files in `approved`, and writes no file while
    /// another file exists.
    #[must_use]
    pub fn write(&self, approved: &[String]) -> BuildPlannerWrite {
        if !self.folder.is_dir() {
            return BuildPlannerWrite::NoFolder;
        }
        let is_approved = |file: &BuildPlannerFile| approved.contains(&file.path);
        let existing: Vec<_> = self
            .files
            .iter()
            .filter(|file| !is_approved(file) && std::fs::symlink_metadata(&file.path).is_ok())
            .map(|file| file.path.clone())
            .collect();
        if !existing.is_empty() {
            return BuildPlannerWrite::Existing(existing);
        }
        let mut written = Vec::new();
        let mut errors = Vec::new();
        for file in &self.files {
            let (path, text) = (Path::new(&file.path), file.text.as_bytes());
            let result = if is_approved(file) {
                write_atomic(path, text)
            } else {
                write_atomic_new(path, text)
            };
            match result {
                Ok(()) => written.push(file.path.clone()),
                Err(source) => errors.push(BuildPlannerWriteError {
                    path: path.to_owned(),
                    source,
                }),
            }
        }
        BuildPlannerWrite::Written {
            files: written,
            errors,
        }
    }
}

impl BuildSession {
    /// Makes the build planner files of `kind` of the active build for the folder `dir`. The name
    /// of a file has the name of the build and the tree version.
    ///
    /// # Errors
    ///
    /// Returns an error if the session cannot be read or the files cannot be generated.
    pub fn planner_export(
        &self,
        dir: &str,
        text: &BuildPlannerText,
        kind: PlannerExportKind,
    ) -> Result<PlannerExport, SessionError> {
        let state = self.lock()?;
        let files = match kind {
            PlannerExportKind::Sets(sets) => {
                let version = state.active_build().and_then(|doc| {
                    let index = usize::try_from(sets.tree_spec).ok()?.checked_sub(1)?;
                    let version = doc.specs.get(index)?.tree_version.as_deref();
                    Some(version.unwrap_or(default_tree_version(doc.game)))
                });
                vec![BuildPlannerFile {
                    path: build_planner_path(&text.name, version, dir),
                    text: state.build_planner_file(text, sets)?,
                }]
            }
            PlannerExportKind::Loadouts => {
                let base = build_planner_path(&text.name, None, dir);
                state.build_planner_loadout_files(text, &base)?
            }
        };
        Ok(PlannerExport {
            folder: PathBuf::from(dir),
            files,
        })
    }
}

#[cfg(test)]
mod tests;
