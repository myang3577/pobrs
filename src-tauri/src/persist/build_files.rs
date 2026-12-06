//! Tauri commands for importing and exporting build XML files on disk.

use std::path::Path;

use tauri::State;

use crate::persist::settings::write_atomic;
use crate::{BuildImportSummary, DesktopState, run_blocking};

impl DesktopState {
    /// Imports a build from a UTF-8 XML or share-code file on disk.
    pub(crate) fn import_build_file(&self, path: &Path) -> Result<BuildImportSummary, String> {
        let content = std::fs::read_to_string(path)
            .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        self.import_build(&content)
    }

    /// Exports the active build XML to `path` atomically.
    ///
    /// Exporting to a standalone XML file does not assign a saved-build name or clear the
    /// saved-builds dirty state.
    pub(crate) fn export_build_file(&self, path: &Path) -> Result<(), String> {
        let xml = self
            .lock()?
            .export_build_xml()
            .map_err(|err| err.to_string())?;
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)
                .map_err(|err| format!("failed to create {}: {err}", parent.display()))?;
        }
        write_atomic(path, xml.as_bytes())
            .map_err(|err| format!("failed to write {}: {err}", path.display()))
    }
}

#[tauri::command]
pub(crate) async fn import_build_file(
    path: String,
    state: State<'_, DesktopState>,
) -> Result<BuildImportSummary, String> {
    run_blocking(state, move |desktop| {
        desktop.import_build_file(Path::new(&path))
    })
    .await
}

#[tauri::command]
pub(crate) async fn export_build_file(
    path: String,
    state: State<'_, DesktopState>,
) -> Result<(), String> {
    run_blocking(state, move |desktop| {
        desktop.export_build_file(Path::new(&path))
    })
    .await
}
