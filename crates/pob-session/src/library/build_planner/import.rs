//! Imports one set from a file saved by the `PoE` 2 build planner.

use std::path::Path;

use pob_build::PlannerImport;

use crate::{BuildSession, BuildView, SessionError};

impl BuildSession {
    /// Reads the planner file and adds the requested set to the active build.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read or the active build cannot use it.
    pub fn import_planner_file(
        &self,
        path: &Path,
        kind: PlannerImport,
        warnings: &mut Vec<String>,
    ) -> Result<BuildView, SessionError> {
        let text = std::fs::read_to_string(path).map_err(|source| SessionError::ReadBuildFile {
            path: path.to_owned(),
            source,
        })?;
        self.edit(|state| {
            *warnings = state.import_planner_set(&text, kind)?;
            Ok(())
        })
    }
}
