//! A snapshot of the paths and contents of a planner export.

use pob_build::{BuildPlannerFile, BuildPlannerSets, BuildPlannerText};

use super::{BuildPlannerWrite, WrittenFile, write_files};
use crate::{Workbench, WorkbenchError};

/// The files generated for a single export request.
pub struct PreparedPlannerExport {
    dir: String,
    files: Vec<BuildPlannerFile>,
}

impl PreparedPlannerExport {
    /// Writes the files, replacing only the approved destinations.
    ///
    /// # Errors
    ///
    /// For a selected-set export, returns the error if its single file could not be written.
    pub fn write_approved(
        &self,
        approved: &[WrittenFile],
        selected: bool,
    ) -> Result<BuildPlannerWrite, WorkbenchError> {
        let allowed = |path: &str| approved.iter().any(|file| file.path == path);
        if selected {
            self.write_selected(allowed)
        } else {
            Ok(self.write(allowed))
        }
    }

    pub(super) fn write(&self, approved: impl Fn(&str) -> bool) -> BuildPlannerWrite {
        write_files(&self.files, approved, &self.dir)
    }

    pub(super) fn write_selected(
        &self,
        approved: impl Fn(&str) -> bool,
    ) -> Result<BuildPlannerWrite, WorkbenchError> {
        let mut result = self.write(approved);
        if let BuildPlannerWrite::Written { errors, .. } = &mut result
            && let Some(err) = errors.pop()
        {
            return Err(err.into());
        }
        Ok(result)
    }
}

impl Workbench {
    /// Prepares the file for a set selection using the active build.
    ///
    /// # Errors
    ///
    /// Returns an error if the session cannot be read or the file cannot be generated.
    pub fn prepare_planner_file(
        &self,
        dir: &str,
        path: String,
        text: &BuildPlannerText,
        sets: BuildPlannerSets,
    ) -> Result<PreparedPlannerExport, WorkbenchError> {
        let text = self.lock()?.build_planner_file(text, sets)?;
        Ok(PreparedPlannerExport {
            dir: dir.to_owned(),
            files: vec![BuildPlannerFile { path, text }],
        })
    }

    /// Prepares one file for each loadout of the active build.
    ///
    /// # Errors
    ///
    /// Returns an error if the session cannot be read or the files cannot be generated.
    pub fn prepare_planner_loadouts(
        &self,
        dir: &str,
        path: &str,
        text: &BuildPlannerText,
    ) -> Result<PreparedPlannerExport, WorkbenchError> {
        let files = self.lock()?.build_planner_loadout_files(text, path)?;
        Ok(PreparedPlannerExport {
            dir: dir.to_owned(),
            files,
        })
    }
}
