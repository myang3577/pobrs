//! Build planner commands.

pub(crate) mod notes;

use pob_app::{
    BuildPlannerSets, BuildPlannerText, build_planner_default_dir, build_planner_display_path,
};
use tauri::{AppHandle, Manager, State};

use crate::{Workbench, run_blocking};
use pob_workbench::library::build_planner::{
    BuildPlannerResponse, loadout_response, single_file_response,
};

fn default_dir(app: &AppHandle) -> Result<String, String> {
    let home = app
        .path()
        .home_dir()
        .map_err(|err| format!("the home directory is unknown: {err}"))?;
    Ok(build_planner_default_dir(&home.to_string_lossy()))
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
    state: State<'_, Workbench>,
) -> Result<String, String> {
    let dir = default_dir(&app)?;
    run_blocking(state, move |desktop| {
        desktop.build_planner_file_path(&dir, &name, tree_spec, current.as_deref())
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
    state: State<'_, Workbench>,
) -> Result<BuildPlannerResponse, String> {
    let dir = default_dir(&app)?;
    let result = run_blocking(state, move |desktop| {
        Ok(desktop.export_build_planner_file(&dir, path, &text, sets, overwrite))
    })
    .await?;
    single_file_response(result).map_err(|err| err.to_string())
}

/// Writes the build planner file of each loadout of the active build next to `path`.
#[tauri::command]
pub(crate) async fn export_build_planner_loadouts(
    app: AppHandle,
    path: String,
    text: BuildPlannerText,
    overwrite: bool,
    state: State<'_, Workbench>,
) -> Result<BuildPlannerResponse, String> {
    let dir = default_dir(&app)?;
    let result = run_blocking(state, move |desktop| {
        Ok(desktop.export_build_planner_loadouts(&dir, &path, &text, overwrite))
    })
    .await?;
    loadout_response(result).map_err(|err| err.to_string())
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
