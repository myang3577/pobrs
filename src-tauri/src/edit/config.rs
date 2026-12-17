use pob_workbench::{BuildView, Workbench};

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

use crate::run_blocking;
use pob_app::{CustomModifierInput, StatDelta};
use pob_data_gen::game_data::ConfigOptionValue;
use pob_workbench::edit::ConfigValue;
use tauri::State;

#[tauri::command]
pub(crate) async fn set_config_input(
    name: String,
    value: ConfigValue,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.set_config_input(name, value)).await
}

#[tauri::command]
pub(crate) async fn remove_config_input(
    name: String,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.remove_config_input(&name)).await
}

#[tauri::command]
pub(crate) async fn set_custom_modifier_blocks(
    blocks: Vec<CustomModifierInput>,
    state: State<'_, Workbench>,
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
    state: State<'_, Workbench>,
) -> Result<Vec<StatDelta>, String> {
    run_blocking(state, move |desktop| {
        desktop.preview_config_value(&id, value)
    })
    .await
}

/// The stat change of toggling a custom modifier block, without a change to the build.
#[tauri::command]
pub(crate) async fn preview_custom_mod_block(
    index: usize,
    enabled: bool,
    state: State<'_, Workbench>,
) -> Result<Vec<StatDelta>, String> {
    run_blocking(state, move |desktop| {
        desktop.preview_custom_mod_block(index, enabled)
    })
    .await
}
