//! Tauri commands that write build planner files of `PoE` 2 (`.build`), as the Import/Export tab of
//! upstream does, and that edit the notes that the files read.

pub(crate) mod notes;

use std::path::Path;

use pob_app::{
    BuildPlannerFile, BuildPlannerSets, BuildPlannerText, build_planner_default_dir,
    build_planner_display_path, build_planner_path,
};
use pob_data_gen::default_tree_version;
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::persist::settings::write_atomic;
use crate::{DesktopState, run_blocking};

/// A written file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct WrittenFile {
    pub(crate) path: String,
    /// Path with the directory of the game shortened, as the tab shows it.
    pub(crate) display_path: String,
}

/// Result of an export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum BuildPlannerWrite {
    /// Nothing was written, because these files exist and the export does not overwrite.
    Existing { files: Vec<WrittenFile> },
    /// The written files, and a message for each file that could not be written.
    Written {
        files: Vec<WrittenFile>,
        errors: Vec<String>,
    },
}

fn default_dir(app: &AppHandle) -> Result<String, String> {
    let home = app
        .path()
        .home_dir()
        .map_err(|err| format!("the home directory is unknown: {err}"))?;
    Ok(build_planner_default_dir(&home.to_string_lossy()))
}

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

fn write(path: &str, text: &str) -> Result<(), String> {
    let path = Path::new(path);
    // Best effort, as upstream: a missing directory makes the write fail.
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        let _ignored = std::fs::create_dir_all(parent);
    }
    write_atomic(path, text.as_bytes())
        .map_err(|_| "Couldn't open the file for writing.".to_owned())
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
            Err(err) => errors.push(format!("{}: {err}", file_name(&file.path))),
        }
    }
    BuildPlannerWrite::Written {
        files: written,
        errors,
    }
}

/// The path of the build planner file of the build `name` with the tree version of the tree spec
/// at the 1-based position `tree_spec` of the active build: in the directory of `current`, or in
/// the directory of the game when `current` is `None`.
#[tauri::command]
pub(crate) async fn build_planner_file_path(
    app: AppHandle,
    name: String,
    tree_spec: u32,
    current: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<String, String> {
    let dir = default_dir(&app)?;
    run_blocking(state, move |desktop| {
        let app_state = desktop.lock()?;
        let index = usize::try_from(tree_spec)
            .ok()
            .and_then(|n| n.checked_sub(1));
        let version = app_state.active_build().and_then(|doc| {
            let spec = doc.specs.get(index?)?;
            let version = spec.tree_version.as_deref();
            Some(version.unwrap_or(default_tree_version(doc.game)).to_owned())
        });
        Ok(build_planner_path(
            &name,
            version.as_deref(),
            current.as_deref(),
            &dir,
        ))
    })
    .await
}

/// The shown form of a path: the part after the directory of the game, or the last part.
#[tauri::command]
pub(crate) async fn build_planner_display_file_path(
    app: AppHandle,
    path: String,
) -> Result<String, String> {
    Ok(build_planner_display_path(&path, &default_dir(&app)?))
}

/// Writes the build planner file of `sets` of the active build to `path`.
#[tauri::command]
pub(crate) async fn export_build_planner_file(
    app: AppHandle,
    path: String,
    text: BuildPlannerText,
    sets: BuildPlannerSets,
    overwrite: bool,
    state: State<'_, DesktopState>,
) -> Result<BuildPlannerWrite, String> {
    let dir = default_dir(&app)?;
    run_blocking(state, move |desktop| {
        let file = desktop
            .lock()?
            .build_planner_file(&text, sets)
            .map_err(|err| err.to_string())?;
        let files = [BuildPlannerFile { path, text: file }];
        match write_files(&files, overwrite, &dir) {
            BuildPlannerWrite::Written { errors, .. } if !errors.is_empty() => {
                Err(errors.join("\n"))
            }
            result => Ok(result),
        }
    })
    .await
}

/// Writes the build planner file of each loadout of the active build next to `path`.
#[tauri::command]
pub(crate) async fn export_build_planner_loadouts(
    app: AppHandle,
    path: String,
    text: BuildPlannerText,
    overwrite: bool,
    state: State<'_, DesktopState>,
) -> Result<BuildPlannerWrite, String> {
    let dir = default_dir(&app)?;
    run_blocking(state, move |desktop| {
        let files = desktop.lock()?.build_planner_loadout_files(&text, &path);
        Ok(match files {
            Ok(files) => write_files(&files, overwrite, &dir),
            Err(err) => BuildPlannerWrite::Written {
                files: Vec::new(),
                errors: vec![err.to_string()],
            },
        })
    })
    .await
}

/// Opens the directory of `path` in the file manager of the system.
#[tauri::command]
pub(crate) async fn open_build_planner_folder(path: String) -> Result<(), String> {
    let dir = path.rfind(['/', '\\']).map_or(".", |at| &path[..=at]);
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(target_os = "windows") {
        "explorer"
    } else {
        "xdg-open"
    };
    std::process::Command::new(opener)
        .arg(dir)
        .spawn()
        .map(|_| ())
        .map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_files_stop_an_export_that_does_not_overwrite() -> Result<(), String> {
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
        std::fs::remove_dir_all(&dir).map_err(|err| err.to_string())
    }
}
