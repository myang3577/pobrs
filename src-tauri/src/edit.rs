use pob_workbench::{BuildView, Workbench};

pub(crate) mod config;
pub(crate) mod items;
pub(crate) mod party;
pub(crate) mod passive;
pub(crate) mod sets;
pub(crate) mod skills;
pub(crate) mod tree_choices;
pub(crate) mod tree_specs;

use crate::run_blocking;
use pob_app::GemPick;
use pob_core::Game;
use pob_workbench::edit::ExportedBuild;
use tauri::State;

#[tauri::command]
pub(crate) async fn new_build(
    game: Game,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.new_build(game)).await
}

#[tauri::command]
pub(crate) async fn set_build_header(
    level: Option<u32>,
    class_name: String,
    ascendancy_name: Option<String>,
    bandit: Option<String>,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.set_build_header(level, &class_name, ascendancy_name.as_deref(), bandit)
    })
    .await
}

#[tauri::command]
pub(crate) async fn set_character_choices(
    bandit: Option<String>,
    pantheon_major: Option<String>,
    pantheon_minor: Option<String>,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.set_character_choices(
            bandit.as_deref(),
            pantheon_major.as_deref(),
            pantheon_minor.as_deref(),
        )
    })
    .await
}

#[tauri::command]
pub(crate) async fn set_main_socket_group(
    main_socket_group: u32,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.set_main_socket_group(main_socket_group)
    })
    .await
}

#[tauri::command]
pub(crate) async fn equip_custom_item(
    slot: String,
    raw_text: String,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.equip_custom_item(&slot, &raw_text)
    })
    .await
}

#[tauri::command]
pub(crate) async fn unequip_slot(
    slot: String,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.unequip_slot(&slot)).await
}

#[tauri::command]
pub(crate) async fn toggle_flask(
    slot: String,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.toggle_flask(&slot)).await
}

#[tauri::command]
pub(crate) async fn add_skill_group(
    label: Option<String>,
    slot: Option<String>,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.add_skill_group(label, slot)).await
}

#[tauri::command]
pub(crate) async fn remove_skill_group(
    group_index: usize,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.remove_skill_group(group_index)
    })
    .await
}

#[tauri::command]
pub(crate) async fn add_gem(
    group_index: usize,
    name_spec: String,
    gem_id: Option<String>,
    skill_id: Option<String>,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.add_gem(
            group_index,
            &gem_pick(&name_spec, gem_id.as_deref(), skill_id.as_deref()),
        )
    })
    .await
}

#[tauri::command]
pub(crate) async fn replace_gem(
    group_index: usize,
    gem_index: usize,
    name_spec: String,
    gem_id: Option<String>,
    skill_id: Option<String>,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        let pick = gem_pick(&name_spec, gem_id.as_deref(), skill_id.as_deref());
        desktop.replace_gem(group_index, gem_index, &pick)
    })
    .await
}

#[tauri::command]
pub(crate) async fn remove_gem(
    group_index: usize,
    gem_index: usize,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.remove_gem(group_index, gem_index)
    })
    .await
}

#[tauri::command]
pub(crate) async fn set_skill_group_full_dps(
    group_index: usize,
    include_in_full_dps: bool,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.set_skill_group_full_dps(group_index, include_in_full_dps)
    })
    .await
}

#[tauri::command]
pub(crate) async fn set_imbued_support(
    group_index: usize,
    imbued_support: Option<String>,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.set_imbued_support(group_index, imbued_support)
    })
    .await
}

#[tauri::command]
pub(crate) async fn toggle_skill_group(
    group_index: usize,
    state: State<'_, Workbench>,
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
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.toggle_gem(group_index, gem_index)
    })
    .await
}

#[tauri::command]
pub(crate) async fn update_notes(
    notes: String,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.update_notes(notes)).await
}

#[tauri::command]
pub(crate) async fn undo_build(state: State<'_, Workbench>) -> Result<BuildView, String> {
    run_blocking(state, Workbench::undo_build).await
}

#[tauri::command]
pub(crate) async fn redo_build(state: State<'_, Workbench>) -> Result<BuildView, String> {
    run_blocking(state, Workbench::redo_build).await
}

#[tauri::command]
pub(crate) async fn export_build(state: State<'_, Workbench>) -> Result<ExportedBuild, String> {
    run_blocking(state, Workbench::export_build).await
}

const fn gem_pick<'a>(
    name_spec: &'a str,
    gem_id: Option<&'a str>,
    skill_id: Option<&'a str>,
) -> GemPick<'a> {
    GemPick {
        name: name_spec,
        gem_id,
        skill_id,
    }
}
