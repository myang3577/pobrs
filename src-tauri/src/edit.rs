//! Tauri commands that edit the active build and export it.
//!
//! Each edit returns the updated [`BuildView`], so one round trip refreshes the whole UI.

use pob_app::{AppError, AppState};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::{BuildView, DesktopState, run_blocking, view_of};

/// A config value sent by the UI.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ConfigValuePayload {
    /// A boolean option.
    Bool {
        /// New value.
        value: bool,
    },
    /// A number option.
    Number {
        /// New value.
        value: f64,
    },
}

/// The active build in both export formats.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExportedBuild {
    /// `PoB` build XML.
    pub xml: String,
    /// `PoB` share code of the XML.
    pub share_code: String,
}

impl DesktopState {
    /// Applies an edit, then returns the view of the edited build.
    ///
    /// The edit stays when the calculation of the view fails, because the build is still valid.
    fn edit<T>(
        &self,
        edit: impl FnOnce(&mut AppState) -> Result<T, AppError>,
    ) -> Result<BuildView, String> {
        let mut state = self.lock()?;
        edit(&mut state).map_err(|err| err.to_string())?;
        view_of(&state)?.ok_or_else(|| AppError::NoActiveBuild.to_string())
    }

    pub(crate) fn toggle_passive_node(&self, node_id: u32) -> Result<BuildView, String> {
        self.edit(|state| state.toggle_passive_node(node_id))
    }

    pub(crate) fn toggle_skill_group(&self, group_index: usize) -> Result<BuildView, String> {
        self.edit(|state| state.toggle_skill_group(group_index))
    }

    pub(crate) fn toggle_gem(
        &self,
        group_index: usize,
        gem_index: usize,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.toggle_gem(group_index, gem_index))
    }

    pub(crate) fn set_config_input(
        &self,
        name: String,
        value: ConfigValuePayload,
    ) -> Result<BuildView, String> {
        self.edit(|state| match value {
            ConfigValuePayload::Bool { value } => state.set_config_bool(name, value),
            ConfigValuePayload::Number { value } => state.set_config_number(name, value),
        })
    }

    pub(crate) fn update_notes(&self, notes: String) -> Result<BuildView, String> {
        self.edit(|state| state.update_notes(notes))
    }

    pub(crate) fn export_build(&self) -> Result<ExportedBuild, String> {
        let state = self.lock()?;
        let xml = state.export_build_xml().map_err(|err| err.to_string())?;
        let share_code = state
            .export_build_share_code()
            .map_err(|err| err.to_string())?;
        Ok(ExportedBuild { xml, share_code })
    }
}

#[tauri::command]
pub(crate) async fn toggle_passive_node(
    node_id: u32,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.toggle_passive_node(node_id)).await
}

#[tauri::command]
pub(crate) async fn toggle_skill_group(
    group_index: usize,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.toggle_skill_group(group_index)
    })
    .await
}

#[tauri::command]
pub(crate) async fn toggle_gem(
    group_index: usize,
    gem_index: usize,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.toggle_gem(group_index, gem_index)
    })
    .await
}

#[tauri::command]
pub(crate) async fn set_config_input(
    name: String,
    value: ConfigValuePayload,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.set_config_input(name, value)).await
}

#[tauri::command]
pub(crate) async fn update_notes(
    notes: String,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.update_notes(notes)).await
}

#[tauri::command]
pub(crate) async fn export_build(state: State<'_, DesktopState>) -> Result<ExportedBuild, String> {
    run_blocking(state, DesktopState::export_build).await
}
