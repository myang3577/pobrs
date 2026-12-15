//! Tauri commands for config input and custom modifier block edits.

use pob_app::{CustomModifierInput, StatDelta};
use pob_data_gen::game_data::ConfigOptionValue;
use serde::Deserialize;
use tauri::State;

use crate::{BuildView, DesktopState, run_blocking};

/// Makes the handler of the given commands and of the commands of the Configuration tab: the
/// options, the config inputs, the custom modifiers, and the Mod Browser.
macro_rules! with_config_commands {
    ($($command:tt)*) => {
        edit::sets::compare::with_compare_commands![
            $($command)*
            build_view::config_views::list_config_options,
            build_view::config_views::list_mod_browser_entries,
            build_view::config_views::check_custom_mod_lines,
            edit::config::preview_config_value,
            edit::config::preview_custom_mod_block,
            edit::config::set_config_input,
            edit::config::remove_config_input,
            edit::config::set_custom_modifier_blocks,
        ]
    };
}
pub(crate) use with_config_commands;

/// A config value sent by the UI.
#[derive(Debug, Clone, PartialEq, Deserialize)]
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
    /// A text option, such as the enemy boss tier.
    Text {
        /// New value.
        value: String,
    },
}

impl DesktopState {
    pub(crate) fn set_config_input(
        &self,
        name: String,
        value: ConfigValuePayload,
    ) -> Result<BuildView, String> {
        self.edit(|state| match value {
            ConfigValuePayload::Bool { value } => state.set_config_bool(name, value),
            ConfigValuePayload::Number { value } => state.set_config_number(name, value),
            ConfigValuePayload::Text { value } => state.set_config_text(&name, &value),
        })
    }

    pub(crate) fn remove_config_input(&self, name: &str) -> Result<BuildView, String> {
        self.edit(|state| state.remove_config_input(name))
    }

    pub(crate) fn set_custom_modifier_blocks(
        &self,
        blocks: Vec<CustomModifierInput>,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.set_custom_modifier_blocks(blocks))
    }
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
pub(crate) async fn remove_config_input(
    name: String,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.remove_config_input(&name)).await
}

#[tauri::command]
pub(crate) async fn set_custom_modifier_blocks(
    blocks: Vec<CustomModifierInput>,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.set_custom_modifier_blocks(blocks)
    })
    .await
}

/// The stat change of setting a config checkbox or list entry, without a change to the build.
#[tauri::command]
pub(crate) async fn preview_config_value(
    id: String,
    value: ConfigOptionValue,
    state: State<'_, DesktopState>,
) -> Result<Vec<StatDelta>, String> {
    run_blocking(state, move |desktop| {
        desktop
            .lock()?
            .preview_config_value(&id, value)
            .map_err(|error| error.to_string())
    })
    .await
}

/// The stat change of toggling a custom modifier block, without a change to the build.
#[tauri::command]
pub(crate) async fn preview_custom_mod_block(
    index: usize,
    enabled: bool,
    state: State<'_, DesktopState>,
) -> Result<Vec<StatDelta>, String> {
    run_blocking(state, move |desktop| {
        desktop
            .lock()?
            .preview_custom_mod_block(index, enabled)
            .map_err(|error| error.to_string())
    })
    .await
}
