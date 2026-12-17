use std::path::Path;

use pob_workbench::WorkbenchError;
use pob_workbench::library::build_planner::{BuildPlannerWrite, WrittenFile};
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum BuildPlannerResponse {
    Existing {
        files: Vec<WrittenFile>,
    },
    Written {
        files: Vec<WrittenFile>,
        errors: Vec<String>,
    },
}

fn write_error_message(path: &Path) -> String {
    let path = path.to_string_lossy();
    let name = path.rsplit(['/', '\\']).next().unwrap_or(&path);
    format!("{name}: Couldn't open the file for writing.")
}

impl From<BuildPlannerWrite> for BuildPlannerResponse {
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

pub(super) fn single_file_response(
    result: Result<BuildPlannerWrite, WorkbenchError>,
) -> Result<BuildPlannerResponse, String> {
    result.map(Into::into).map_err(|err| match err {
        WorkbenchError::PlannerWrite(err) => write_error_message(&err.path),
        err => err.to_string(),
    })
}

pub(super) fn loadout_response(
    result: Result<BuildPlannerWrite, WorkbenchError>,
) -> Result<BuildPlannerResponse, String> {
    match result {
        Ok(result) => Ok(result.into()),
        Err(WorkbenchError::Application(err)) => Ok(BuildPlannerResponse::Written {
            files: Vec::new(),
            errors: vec![err.to_string()],
        }),
        Err(err) => Err(err.to_string()),
    }
}
