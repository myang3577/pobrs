//! Importing and exporting build XML files on disk.

use crate::SessionError;

use std::path::Path;

use pob_build::{ImportTarget, OldVersion};

use crate::settings::store::write_atomic;
use crate::{BuildImportSummary, BuildSession};

impl BuildSession {
    /// Imports a build from a UTF-8 XML, share-code, or build planner file on disk. `old` tells
    /// what a build for another game version does.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read or the build cannot be imported.
    pub fn import_build_file(
        &self,
        path: &Path,
        old: OldVersion,
    ) -> Result<BuildImportSummary, SessionError> {
        let content = std::fs::read_to_string(path).map_err(|err| SessionError::ReadBuildFile {
            path: path.to_path_buf(),
            source: err,
        })?;
        self.import_build_to(&content, ImportTarget::New, None, old)
    }

    /// Exports the active build XML to `path` atomically.
    ///
    /// Exporting to a standalone XML file does not assign a saved-build name or clear the
    /// saved-builds dirty state.
    ///
    /// # Errors
    ///
    /// Returns an error if there is no active build or the file cannot be written.
    pub fn export_build_file(&self, path: &Path) -> Result<(), SessionError> {
        let xml = self.lock()?.export_build_xml()?;
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(|err| SessionError::CreateBuildDirectory {
                path: parent.to_path_buf(),
                source: err,
            })?;
        }
        write_atomic(path, xml.as_bytes()).map_err(|err| SessionError::WriteBuildFile {
            path: path.to_path_buf(),
            source: err,
        })
    }
}
