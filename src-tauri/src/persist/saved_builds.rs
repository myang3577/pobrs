//! Tauri commands for builds saved on this computer.

use std::sync::Arc;

use pob_app::{
    AppError, BuildDiff, GameBundle, active_spec, allocation_counts, evaluate_build,
    evaluate_build_with_config, import_build_input,
};
use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use tauri::State;

use crate::build_view::{self, SessionView};
use crate::{BuildView, DesktopState, run_blocking};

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
    /// It replaces the saved build of the active build. Like upstream, it does not replace
    /// another saved build.
    ///
    /// The exported document becomes the clean state, so an edit made while the file is written
    /// stays unsaved. A build that replaced the active build in that time keeps its own state.
    /// The store trims `name`, so the active build uses the trimmed name too.
    pub(crate) fn save_build(&self, name: &str) -> Result<Vec<String>, String> {
        let name = name.trim();
        let (snapshot, is_active_name) = {
            let state = self.lock()?;
            let snapshot = state.save_snapshot().map_err(|err| err.to_string())?;
            (snapshot, state.active_build_name() == Some(name))
        };
        if is_active_name {
            self.builds.save(name, &snapshot.xml)
        } else {
            self.builds.save_new(name, &snapshot.xml)
        }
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
        self.view_with_output(&state, import.output)
            .map_err(|err| err.to_string())
    }

    /// Reads and parses a saved build, and returns it with the loaded game data of its game.
    ///
    /// Only the game check holds the state lock. A build of another game is an error.
    fn saved_build_with_bundle(
        &self,
        name: &str,
    ) -> Result<(BuildDocument, Arc<GameBundle>), String> {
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
        let bundle = state
            .bundle_shared(doc.game)
            .ok_or_else(|| format!("load {} game data to compare", game_label(doc.game)))?;
        Ok((doc, bundle))
    }

    /// Evaluates a saved build without modifying the active build, history, or dirty state.
    /// The calculation runs outside the state lock.
    pub(crate) fn evaluate_saved_build(&self, name: &str) -> Result<BuildView, String> {
        let (doc, bundle) = self.saved_build_with_bundle(name.trim())?;
        let output = evaluate_build_with_config(&doc, &bundle).map_err(|err| err.to_string())?;
        let spec_version = active_spec(&doc).and_then(|spec| spec.tree_version.as_deref());
        let tree = bundle
            .tree_for_version(spec_version)
            .map_err(|err| err.to_string())?;
        let counts = allocation_counts(&doc, Some(tree), Some(&output));
        // A separate cache keeps the item metadata of the active build for its next view.
        build_view::build_view(
            &doc,
            Some(tree),
            Some(&bundle),
            Some(output),
            counts,
            SessionView::default(),
            &mut build_view::ItemViewCache::default(),
        )
        .map_err(|err| err.to_string())
    }

    /// Compares the active build, as the base, with a saved build, as the target. It does not
    /// modify the active build, history, or dirty state. Both builds are evaluated and compared
    /// outside the state lock, reusing any cached calculation of the active build.
    pub(crate) fn compare_saved_build(&self, name: &str) -> Result<BuildDiff, String> {
        if self.lock()?.active_build().is_none() {
            return Err(AppError::NoActiveBuild.to_string());
        }
        let name = name.trim();
        let xml = self.builds.load(name).map_err(|err| err.to_string())?;
        let target_doc = import_build_input(&xml).map_err(|err| err.to_string())?;
        let (base_doc, cached_base_output, bundle) = {
            let state = self.lock()?;
            let base_doc = state
                .active_build()
                .cloned()
                .ok_or_else(|| AppError::NoActiveBuild.to_string())?;
            if target_doc.game != base_doc.game {
                return Err(format!(
                    "{name} is a {} build. Switch game to compare.",
                    game_label(target_doc.game)
                ));
            }
            let bundle = state.bundle_shared(target_doc.game).ok_or_else(|| {
                format!("load {} game data to compare", game_label(target_doc.game))
            })?;
            (base_doc, state.cached_active_output(), bundle)
        };
        let target_output = evaluate_build(&target_doc, &bundle).map_err(|err| err.to_string())?;
        let base_output = match cached_base_output {
            Some(output) => output,
            None => evaluate_build(&base_doc, &bundle).map_err(|err| err.to_string())?,
        };
        Ok(pob_core::compare::compare_builds(
            &base_doc,
            &target_doc,
            Some(&base_output.stats),
            Some(&target_output.stats),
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
pub(crate) async fn compare_saved_build(
    name: String,
    state: State<'_, DesktopState>,
) -> Result<BuildDiff, String> {
    run_blocking(state, move |desktop| desktop.compare_saved_build(&name)).await
}

#[tauri::command]
pub(crate) async fn delete_saved_build(
    name: String,
    state: State<'_, DesktopState>,
) -> Result<Vec<String>, String> {
    run_blocking(state, move |desktop| desktop.delete_saved_build(&name)).await
}
