//! Tauri commands for builds saved on this computer.

use pob_app::{active_spec, allocation_counts, evaluate_build, import_build_input};
use pob_core::Game;
use tauri::State;

use crate::build_view::{self, SessionView};
use crate::{BuildView, DesktopState, run_blocking, view_with_output};

const fn game_label(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "PoE 1",
        Game::Poe2 => "PoE 2",
    }
}

impl DesktopState {
    pub(crate) fn list_saved_builds(&self) -> Result<Vec<String>, String> {
        self.builds.list().map_err(|err| err.to_string())
    }

    /// Saves the active build under `name`. Returns the names of all saved builds.
    ///
    /// The exported document becomes the clean state, so an edit made while the file is written
    /// stays unsaved. A build that replaced the active build in that time keeps its own state.
    /// The store trims `name`, so the active build uses the trimmed name too.
    pub(crate) fn save_build(&self, name: &str) -> Result<Vec<String>, String> {
        let name = name.trim();
        let snapshot = self
            .lock()?
            .save_snapshot()
            .map_err(|err| err.to_string())?;
        self.builds
            .save(name, &snapshot.xml)
            .map_err(|err| err.to_string())?;
        self.lock()?.mark_saved_snapshot(name, &snapshot);
        self.list_saved_builds()
    }

    /// Makes a saved build the active build. It clears the undo history.
    pub(crate) fn load_saved_build(&self, name: &str) -> Result<BuildView, String> {
        let name = name.trim();
        let xml = self.builds.load(name).map_err(|err| err.to_string())?;
        let mut state = self.lock()?;
        let import = state.import_build(&xml).map_err(|err| err.to_string())?;
        state.mark_saved(name);
        view_with_output(&state, import.output)
            .ok_or_else(|| pob_app::AppError::NoActiveBuild.to_string())
    }

    /// Evaluates a saved build without modifying the active build, history, or dirty state.
    pub(crate) fn evaluate_saved_build(&self, name: &str) -> Result<BuildView, String> {
        let name = name.trim();
        let xml = self.builds.load(name).map_err(|err| err.to_string())?;
        let doc = import_build_input(&xml).map_err(|err| err.to_string())?;
        let state = self.lock()?;
        let active_game = state
            .active_build()
            .map_or_else(|| state.active_game(), |active| active.game);
        if doc.game != active_game {
            return Err(format!(
                "{name} is a {} build. Switch game to compare.",
                game_label(doc.game)
            ));
        }
        let Some(bundle) = state.bundle(doc.game) else {
            return Err(format!(
                "load {} game data to compare",
                game_label(doc.game)
            ));
        };
        let output = evaluate_build(&doc, bundle).map_err(|err| err.to_string())?;
        let spec_version = active_spec(&doc).and_then(|spec| spec.tree_version.as_deref());
        let tree = bundle.tree_for_version(spec_version);
        let counts = allocation_counts(&doc, Some(tree));
        Ok(build_view::build_view(
            &doc,
            Some(tree),
            Some(bundle),
            Some(output),
            counts,
            SessionView::default(),
        ))
    }

    /// Deletes a saved build. Returns the names of the remaining saved builds.
    ///
    /// When it is the active build, the active build has no saved name and becomes unsaved.
    pub(crate) fn delete_saved_build(&self, name: &str) -> Result<Vec<String>, String> {
        let name = name.trim();
        self.builds.delete(name).map_err(|err| err.to_string())?;
        self.lock()?.forget_saved_name(name);
        self.list_saved_builds()
    }
}

#[tauri::command]
pub(crate) async fn list_saved_builds(
    state: State<'_, DesktopState>,
) -> Result<Vec<String>, String> {
    run_blocking(state, DesktopState::list_saved_builds).await
}

#[tauri::command]
pub(crate) async fn save_build(
    name: String,
    state: State<'_, DesktopState>,
) -> Result<Vec<String>, String> {
    run_blocking(state, move |desktop| desktop.save_build(&name)).await
}

#[tauri::command]
pub(crate) async fn load_saved_build(
    name: String,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.load_saved_build(&name)).await
}

#[tauri::command]
pub(crate) async fn evaluate_saved_build(
    name: String,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.evaluate_saved_build(&name)).await
}

#[tauri::command]
pub(crate) async fn delete_saved_build(
    name: String,
    state: State<'_, DesktopState>,
) -> Result<Vec<String>, String> {
    run_blocking(state, move |desktop| desktop.delete_saved_build(&name)).await
}
