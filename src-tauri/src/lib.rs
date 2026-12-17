//! Tauri v2 desktop backend for `pobrs`.

mod assets;
mod base_items;
mod build_view;
mod edit;
mod gems;
mod import;
#[macro_use]
mod persist;
mod tree_view;

use std::path::Path;

use persist::{
    build_files, build_planner, bundled_data, close_guard, saved_builds, shared_item_sets,
    shared_items, view_state,
};
use pob_core::Game;
use pob_workbench::settings::{CloseGuard, DesktopStatus};
use pob_workbench::{Workbench, WorkbenchError};
use tauri::{Manager, State};

pub use pob_workbench::edit::{ConfigValue as ConfigValuePayload, ExportedBuild};
pub use pob_workbench::import::BuildImportSummary;
pub use pob_workbench::{BuildView, SessionView};
pub use tree_view::TreeGraphView;

/// Offloads blocking desktop state work onto Tauri's blocking thread pool.
pub(crate) async fn run_blocking<T: Send + 'static>(
    state: State<'_, Workbench>,
    work: impl FnOnce(&Workbench) -> Result<T, WorkbenchError> + Send + 'static,
) -> Result<T, String> {
    let desktop = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || work(&desktop))
        .await
        .map_err(|err| format!("background task failed: {err}"))?
        .map_err(|err| err.to_string())
}

#[tauri::command]
async fn get_app_status(state: State<'_, Workbench>) -> Result<DesktopStatus, String> {
    run_blocking(state, Workbench::status).await
}

#[tauri::command]
async fn switch_game(game: Game, state: State<'_, Workbench>) -> Result<DesktopStatus, String> {
    run_blocking(state, move |desktop| desktop.switch_game(game)).await
}

#[tauri::command]
async fn load_game_data(
    game: Game,
    dir: String,
    state: State<'_, Workbench>,
) -> Result<DesktopStatus, String> {
    run_blocking(state, move |desktop| {
        desktop.load_game_data(game, Path::new(&dir))
    })
    .await
}

#[tauri::command]
async fn get_build_view(state: State<'_, Workbench>) -> Result<Option<BuildView>, String> {
    run_blocking(state, Workbench::build_view).await
}

fn desktop_builder() -> tauri::Builder<tauri::Wry> {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(import::opened_links::OpenedLinks::from_args(
            std::env::args().skip(1),
        ))
        .register_asynchronous_uri_scheme_protocol("pobrs-asset", |ctx, request, responder| {
            let uri = request.uri().to_string();
            let state = ctx
                .app_handle()
                .try_state::<Workbench>()
                .map(|state| state.inner().clone());
            // Sprite sheets are several MB; read them off the WebView thread.
            tauri::async_runtime::spawn_blocking(move || {
                let response = state.map_or_else(assets::AssetResponse::not_found, |state| {
                    assets::handle_asset_request(&state, &uri)
                });
                responder.respond(response.into_http_response());
            });
        })
        .manage(CloseGuard::default())
        .on_window_event(close_guard::handle_window_event)
        .on_menu_event(|app, event| close_guard::handle_menu_event(app, &event));
    #[cfg(target_os = "macos")]
    let builder = builder.menu(close_guard::guarded_menu);
    builder.setup(|app| {
        let data_dir = app.path().app_data_dir()?;
        let state = Workbench::new(data_dir.join("builds"), data_dir.join("settings.json"));
        state.restore_data_dirs(&bundled_data::dir(app));
        state.reopen_last_build();
        app.manage(state);
        Ok(())
    })
}

/// The handler of every desktop command.
fn command_handler() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    edit::config::with_config_commands![
        get_app_status,
        switch_game,
        import::build_import::import_build,
        import::build_import::check_build_input,
        import::opened_links::take_opened_links,
        load_game_data,
        assets::get_game_asset_manifest,
        get_build_view,
        build_view::breakdown::get_stat_breakdown,
        build_view::breakdown::get_sidebar_breakdown,
        build_view::breakdown::inspect_calcs,
        tree_view::get_tree_viewport_data,
        base_items::list_base_items,
        base_items::list_uniques,
        base_items::list_runes,
        base_items::list_rares,
        base_items::list_viscera,
        base_items::rank_items,
        edit::passive::toggle_passive_node,
        edit::passive::preview_node_toggle,
        edit::passive::allocate_passive_nodes,
        edit::passive::reset_tree,
        edit::passive::preview_nodes_allocation,
        edit::passive::compute_node_power,
        edit::passive::rank_anoints,
        edit::passive::export_active_tree_url,
        edit::passive::import_tree_url,
        edit::passive::compare_tree_specs,
        edit::passive::timeless_finder_catalog,
        edit::passive::find_timeless_seeds,
        edit::passive::timeless_fallback_weights,
        edit::passive::apply_timeless_seed,
        edit::new_build,
        edit::set_build_header,
        edit::set_character_choices,
        edit::tree_choices::make_tree_choice,
        edit::tree_choices::preview_tree_choice,
        edit::sets::set_active_spec,
        edit::sets::set_active_item_set,
        edit::sets::set_weapon_set,
        edit::sets::set_active_skill_set,
        edit::sets::set_active_config_set,
        edit::sets::switch_loadout,
        edit::sets::edit_loadout,
        edit::sets::create_set,
        edit::sets::duplicate_set,
        edit::sets::rename_set,
        edit::sets::delete_set,
        edit::sets::move_set,
        edit::sets::convert_tree_spec,
        edit::sets::convert_all_tree_specs,
        edit::set_main_socket_group,
        edit::equip_custom_item,
        edit::unequip_slot,
        edit::toggle_flask,
        edit::items::item_card,
        edit::items::migrated_item_text,
        edit::items::toggle_item_mod_line,
        edit::items::compare_item,
        edit::items::add_item,
        edit::items::display::open_build_item,
        edit::items::display::open_item_text,
        edit::items::display::set_display_item_text,
        edit::items::display::close_display_item,
        edit::items::display::save_display_item,
        edit::items::delete_item,
        edit::items::delete_items,
        edit::items::set_item_rune,
        edit::items::set_character_rune,
        edit::items::set_item_variant,
        edit::items::set_item_variant_slot,
        edit::items::set_item_mod_range,
        edit::items::update_item_craft,
        edit::items::equip_pool_item,
        edit::items::sort_item_list,
        edit::items::move_item,
        edit::add_skill_group,
        edit::remove_skill_group,
        edit::add_gem,
        edit::replace_gem,
        edit::remove_gem,
        edit::set_skill_group_full_dps,
        edit::set_imbued_support,
        edit::toggle_skill_group,
        edit::toggle_gem,
        build_planner::notes::build_planner_note,
        build_planner::notes::set_build_planner_note,
        build_planner::notes::set_build_planner_generated_item_text,
        edit::update_notes,
        edit::party::edit_party,
        edit::undo_build,
        edit::redo_build,
        edit::export_build,
    ]
}

/// Starts the Tauri desktop runtime.
///
/// # Errors
///
/// Returns an error if Tauri fails to initialize or run the application window.
pub fn run() -> Result<(), tauri::Error> {
    desktop_builder()
        .invoke_handler(command_handler())
        .build(tauri::generate_context!())?
        .run(|app, event| {
            close_guard::handle_run_event(app, &event);
            #[cfg(target_os = "macos")]
            import::opened_links::handle_run_event(app, &event);
        });
    Ok(())
}

#[cfg(test)]
mod tests;
