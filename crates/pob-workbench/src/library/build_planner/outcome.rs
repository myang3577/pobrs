//! What a build planner export did, with each failure as the message that the tab shows.

use std::path::Path;

use super::{BuildPlannerWrite, WrittenFile};
use crate::WorkbenchError;

/// The result of an export for the Import/Export tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildPlannerOutcome {
    /// Nothing was written, because these files exist and the export does not overwrite.
    Existing {
        /// The files that exist.
        files: Vec<WrittenFile>,
    },
    /// The written files and a message for each file that could not be written.
    Written {
        /// The written files.
        files: Vec<WrittenFile>,
        /// Messages of the failed files.
        errors: Vec<String>,
    },
}

/// A failed export, with the message that the tab shows.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct BuildPlannerExportError(String);

fn write_error_message(path: &Path) -> String {
    let path = path.to_string_lossy();
    let name = path.rsplit(['/', '\\']).next().unwrap_or(&path);
    format!("{name}: Couldn't open the file for writing.")
}

impl From<BuildPlannerWrite> for BuildPlannerOutcome {
    fn from(result: BuildPlannerWrite) -> Self {
        match result {
            BuildPlannerWrite::Existing { files } => Self::Existing { files },
            BuildPlannerWrite::Written { files, errors } => Self::Written {
                files,
                errors: errors
                    .into_iter()
                    .map(|err| write_error_message(&err.path))
                    .collect(),
            },
        }
    }
}

/// The outcome of the export of the selected sets. A failed write is an error.
///
/// # Errors
///
/// Returns the message of a failed generation or write.
pub fn single_file_outcome(
    result: Result<BuildPlannerWrite, WorkbenchError>,
) -> Result<BuildPlannerOutcome, BuildPlannerExportError> {
    result
        .map(Into::into)
        .map_err(|err| match err {
            WorkbenchError::PlannerWrite(err) => write_error_message(&err.path),
            err => err.to_string(),
        })
        .map_err(BuildPlannerExportError)
}

/// The outcome of the export of all loadouts. A failed generation is one of the listed failures.
///
/// # Errors
///
/// Returns the message of a session failure.
pub fn loadout_outcome(
    result: Result<BuildPlannerWrite, WorkbenchError>,
) -> Result<BuildPlannerOutcome, BuildPlannerExportError> {
    match result {
        Ok(result) => Ok(result.into()),
        Err(WorkbenchError::Application(err)) => Ok(BuildPlannerOutcome::Written {
            files: Vec::new(),
            errors: vec![err.to_string()],
        }),
        Err(err) => Err(BuildPlannerExportError(err.to_string())),
    }
}
