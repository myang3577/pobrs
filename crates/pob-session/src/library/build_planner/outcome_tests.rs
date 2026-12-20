use std::io;

use pob_build::BuildError;

use super::outcome::{BuildPlannerOutcome, loadout_outcome, single_file_outcome};
use super::{BuildPlannerWrite, BuildPlannerWriteError, WrittenFile};
use crate::SessionError;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn write_failure() -> BuildPlannerWriteError {
    BuildPlannerWriteError {
        path: r"C:\builds\failed.build".into(),
        source: io::Error::from(io::ErrorKind::PermissionDenied),
    }
}

#[test]
fn single_export_rejects_write_and_generation_failures() {
    let write = single_file_outcome(Err(write_failure().into()));
    assert_eq!(
        write.err().map(|err| err.to_string()).as_deref(),
        Some("failed.build: Couldn't open the file for writing.")
    );
    let generation = single_file_outcome(Err(BuildError::NoActiveBuild.into()));
    assert_eq!(
        generation.err().map(|err| err.to_string()).as_deref(),
        Some("no build is imported")
    );
}

#[test]
fn loadout_export_lists_failures_with_the_written_files() -> TestResult {
    let result = loadout_outcome(Ok(BuildPlannerWrite::Written {
        files: vec![WrittenFile {
            path: "/builds/ok.build".to_owned(),
            display_path: "ok.build".to_owned(),
        }],
        errors: vec![write_failure()],
    }))?;
    assert_eq!(
        result,
        BuildPlannerOutcome::Written {
            files: vec![WrittenFile {
                path: "/builds/ok.build".to_owned(),
                display_path: "ok.build".to_owned(),
            }],
            errors: vec!["failed.build: Couldn't open the file for writing.".to_owned()],
        }
    );
    Ok(())
}

#[test]
fn loadout_export_lists_generation_failures_and_rejects_session_failures() -> TestResult {
    let result = loadout_outcome(Err(BuildError::NoActiveBuild.into()))?;
    assert_eq!(
        result,
        BuildPlannerOutcome::Written {
            files: Vec::new(),
            errors: vec!["no build is imported".to_owned()],
        }
    );
    let session = loadout_outcome(Err(SessionError::Internal(
        "index out of bounds".to_owned(),
    )));
    assert_eq!(
        session.err().map(|err| err.to_string()).as_deref(),
        Some("an internal error stopped the operation: index out of bounds")
    );
    Ok(())
}

#[test]
fn export_lists_existing_files_for_overwrite_confirmation() -> TestResult {
    let result = single_file_outcome(Ok(BuildPlannerWrite::Existing {
        files: vec![WrittenFile {
            path: "/builds/existing.build".to_owned(),
            display_path: "existing.build".to_owned(),
        }],
    }))?;
    assert_eq!(
        result,
        BuildPlannerOutcome::Existing {
            files: vec![WrittenFile {
                path: "/builds/existing.build".to_owned(),
                display_path: "existing.build".to_owned(),
            }],
        }
    );
    Ok(())
}
