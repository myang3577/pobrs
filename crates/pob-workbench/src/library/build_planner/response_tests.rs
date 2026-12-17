use std::io;

use pob_app::AppError;
use serde_json::json;

use super::response::{loadout_response, single_file_response};
use super::{BuildPlannerWrite, BuildPlannerWriteError, WrittenFile};
use crate::WorkbenchError;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn write_failure() -> BuildPlannerWriteError {
    BuildPlannerWriteError {
        path: r"C:\builds\failed.build".into(),
        source: io::Error::from(io::ErrorKind::PermissionDenied),
    }
}

#[test]
fn single_export_rejects_write_and_generation_failures() {
    let write = single_file_response(Err(write_failure().into()));
    assert_eq!(
        write.err().map(|err| err.to_string()).as_deref(),
        Some("failed.build: Couldn't open the file for writing.")
    );
    let generation = single_file_response(Err(AppError::NoActiveBuild.into()));
    assert_eq!(
        generation.err().map(|err| err.to_string()).as_deref(),
        Some("no build is imported")
    );
}

#[test]
fn loadout_export_lists_failures_with_the_written_files() -> TestResult {
    let result = loadout_response(Ok(BuildPlannerWrite::Written {
        files: vec![WrittenFile {
            path: "/builds/ok.build".to_owned(),
            display_path: "ok.build".to_owned(),
        }],
        errors: vec![write_failure()],
    }))?;
    assert_eq!(
        serde_json::to_value(result)?,
        json!({
            "kind": "written",
            "files": [{"path": "/builds/ok.build", "display_path": "ok.build"}],
            "errors": ["failed.build: Couldn't open the file for writing."]
        })
    );
    Ok(())
}

#[test]
fn loadout_export_lists_generation_failures_and_rejects_session_failures() -> TestResult {
    let result = loadout_response(Err(AppError::NoActiveBuild.into()))?;
    assert_eq!(
        serde_json::to_value(result)?,
        json!({"kind": "written", "files": [], "errors": ["no build is imported"]})
    );
    let session = loadout_response(Err(WorkbenchError::SessionUnavailable));
    assert_eq!(
        session.err().map(|err| err.to_string()).as_deref(),
        Some("application session lock poisoned")
    );
    Ok(())
}

#[test]
fn export_lists_existing_files_for_overwrite_confirmation() -> TestResult {
    let result = single_file_response(Ok(BuildPlannerWrite::Existing {
        files: vec![WrittenFile {
            path: "/builds/existing.build".to_owned(),
            display_path: "existing.build".to_owned(),
        }],
    }))?;
    assert_eq!(
        serde_json::to_value(result)?,
        json!({
            "kind": "existing",
            "files": [{"path": "/builds/existing.build", "display_path": "existing.build"}]
        })
    );
    Ok(())
}
