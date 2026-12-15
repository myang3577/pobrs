//! Tauri v2 desktop backend for `pobrs`.

mod assets;
mod base_items;
mod build_view;
mod edit;
mod gems;
mod import;
#[macro_use]
mod persist;
mod system_opener;
mod tree_view;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use persist::settings::{DesktopStatus, SettingsStore};
use persist::{
    build_files, build_planner, bundled_data, close_guard, saved_builds, shared_item_sets,
    shared_items, view_state,
};
use pob_app::{AppError, AppState, SavedBuildsStore, SharedItemsStore, UnifiedCalcOutput};
use pob_core::Game;
use tauri::{Manager, State};

use build_view::DisplayItemView;
pub use build_view::{BuildView, SessionView};
pub use edit::{ConfigValuePayload, ExportedBuild};
pub use import::BuildImportSummary;
pub use tree_view::TreeGraphView;

/// Shared desktop application state managed by Tauri.
#[derive(Debug, Clone)]
pub struct DesktopState {
    session: Arc<Mutex<AppState>>,
    /// Item view metadata of the last view of the active build.
    item_views: Arc<Mutex<build_view::ItemViewCache>>,
    builds: SavedBuildsStore,
    shared_items: SharedItemsStore,
    shared_item_sets: PathBuf,
    settings: SettingsStore,
    assets: assets::AssetStore,
}

/// Offloads blocking desktop state work onto Tauri's blocking thread pool.
pub(crate) async fn run_blocking<T: Send + 'static>(
    state: State<'_, DesktopState>,
    work: impl FnOnce(&DesktopState) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let desktop = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || work(&desktop))
        .await
        .map_err(|err| format!("background task failed: {err}"))?
}

impl DesktopState {
    /// Creates a new desktop state initialized to Path of Exile 1 with a clean Level 1 build.
    /// Saved builds live in `builds_dir`, and shared items next to it. Settings live in the file
    /// `settings_path`.
    #[must_use]
    pub fn new(builds_dir: PathBuf, settings_path: PathBuf) -> Self {
        let mut session = AppState::new();
        let _ = session.new_build(Game::Poe1);
        Self {
            session: Arc::new(Mutex::new(session)),
            item_views: Arc::default(),
            shared_items: SharedItemsStore::new(builds_dir.with_file_name("shared-items")),
            shared_item_sets: builds_dir.with_file_name("shared-item-sets"),
            builds: SavedBuildsStore::new(builds_dir),
            settings: SettingsStore::open(settings_path),
            assets: assets::AssetStore::default(),
        }
    }

    fn lock(&self) -> Result<MutexGuard<'_, AppState>, String> {
        self.session
            .lock()
            .map_err(|_| "application session lock poisoned".to_owned())
    }

    fn import_build(&self, input: &str) -> Result<BuildImportSummary, String> {
        self.import_build_to(input, pob_app::ImportTarget::New, None)
    }

    /// Builds the UI view of the active build using an already-calculated output. `state` is
    /// the locked session of `self`.
    pub(crate) fn view_with_output(
        &self,
        state: &AppState,
        output: Option<UnifiedCalcOutput>,
    ) -> Result<BuildView, AppError> {
        let doc = state.active_build().ok_or(AppError::NoActiveBuild)?;
        let counts = state.allocation_counts(output.as_ref())?;
        // Each cache entry is checked against its item before use, so a poisoned cache is valid.
        let mut item_views = self
            .item_views
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let bundle = state.bundle_shared(doc.game);
        let mut view = build_view::build_view(
            doc,
            state.active_tree()?,
            bundle.as_ref(),
            output,
            counts,
            SessionView::of(state),
            &mut item_views,
        )?;
        DisplayItemView::show(&mut view, state.display_item(), doc, bundle.as_ref());
        Ok(view)
    }

    /// Calculates the active build, if the game data is loaded, and builds its UI view. `state`
    /// is the locked session of `self`.
    pub(crate) fn view_of(&self, state: &AppState) -> Result<Option<BuildView>, String> {
        if state.active_build().is_none() {
            return Ok(None);
        }
        let output = state
            .evaluate_active_build()
            .map_err(|err| err.to_string())?;
        self.view_with_output(state, output)
            .map(Some)
            .map_err(|err| err.to_string())
    }

    fn build_view(&self) -> Result<Option<BuildView>, String> {
        self.view_of(&*self.lock()?)
    }

    pub(crate) fn is_dirty(&self) -> bool {
        self.lock().is_ok_and(|state| state.is_dirty())
    }
}

#[tauri::command]
async fn get_app_status(state: State<'_, DesktopState>) -> Result<DesktopStatus, String> {
    run_blocking(state, DesktopState::status).await
}

#[tauri::command]
async fn switch_game(game: Game, state: State<'_, DesktopState>) -> Result<DesktopStatus, String> {
    run_blocking(state, move |desktop| desktop.switch_game(game)).await
}

#[tauri::command]
async fn load_game_data(
    game: Game,
    dir: String,
    state: State<'_, DesktopState>,
) -> Result<DesktopStatus, String> {
    run_blocking(state, move |desktop| {
        desktop.load_game_data(game, Path::new(&dir))
    })
    .await
}

#[tauri::command]
async fn get_build_view(state: State<'_, DesktopState>) -> Result<Option<BuildView>, String> {
    run_blocking(state, DesktopState::build_view).await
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
                .try_state::<DesktopState>()
                .map(|state| state.inner().clone());
            // Sprite sheets are several MB; read them off the WebView thread.
            tauri::async_runtime::spawn_blocking(move || {
                let response = state.map_or_else(assets::AssetResponse::not_found, |state| {
                    assets::handle_asset_request(&state, &uri)
                });
                responder.respond(response.into_http_response());
            });
        })
        .manage(close_guard::CloseGuard::default())
        .on_window_event(close_guard::handle_window_event)
        .on_menu_event(|app, event| close_guard::handle_menu_event(app, &event));
    #[cfg(target_os = "macos")]
    let builder = builder.menu(close_guard::guarded_menu);
    builder.setup(|app| {
        let data_dir = app.path().app_data_dir()?;
        let state = DesktopState::new(data_dir.join("builds"), data_dir.join("settings.json"));
        // Only `tauri.release.conf.json` makes the bundle active.
        let release = app.config().bundle.active;
        state.restore_data_dirs(&bundled_data::dir(release, || app.path().resource_dir()));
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
        system_opener::open_external_url,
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
pub(crate) mod edit_tests;

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::json;

    use pob_app::GameBundle;
    use pob_data_gen::default_tree_version;

    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    pub(crate) const POE1_XML: &str = "<PathOfBuilding><Build level=\"30\" className=\"Marauder\" \
        mainSocketGroup=\"1\"/>\
        <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1,2\"/></Tree>\
        <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"><Skill enabled=\"true\" \
        slot=\"Weapon 1\" label=\"Main\"><Gem nameSpec=\"Cleave\" level=\"20\" \
        quality=\"5\" enabled=\"true\" count=\"1\"/></Skill></SkillSet></Skills>\
        <Items activeItemSet=\"1\"><Item id=\"1\">Rarity: RARE\nDoom Bite\nSteel Ring\n\
        +10 to Strength</Item><ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"1\"/>\
        <Slot name=\"Ring 2\" itemId=\"0\"/></ItemSet></Items>\
        <Config><Input name=\"enemyIsBoss\" string=\"Pinnacle\"/>\
        <Input name=\"usePowerCharges\" boolean=\"true\"/></Config>\
        <Notes>Leveling notes</Notes></PathOfBuilding>";

    pub(crate) fn test_bundle_internal(
        game: Game,
    ) -> Result<GameBundle, Box<dyn std::error::Error>> {
        let tree: pob_data_gen::tree::PassiveTreeData = serde_json::from_value(json!({
            "mastery_effects": {},
            "game": game, "tree_version": default_tree_version(game),
            "upstream_commit": "test",
            "classes": [{"id": 1, "name": "Marauder", "base_str": 20, "base_dex": 10,
                         "base_int": 10, "start_node": 1, "ascendancies": [
                             {"id": "Juggernaut", "name": "Juggernaut"},
                             {"id": "Berserker", "name": "Berserker"}
                         ]}],
            "groups": [{"id": 7, "x": 100.0, "y": 200.0, "orbits": [0, 1], "nodes": [1, 2]}],
            "nodes": [
                {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 1, "name": "Start", "kind": "class_start", "ascendancy_name": null,
                 "class_start_index": null, "group_id": 7, "orbit": 0, "orbit_index": 0,
                 "out_edges": [2], "in_edges": [], "stats": [], "grant_passive_points": 0},
                {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 2, "name": "Brute", "kind": "notable", "ascendancy_name": null,
                 "class_start_index": null, "group_id": 7, "orbit": 1, "orbit_index": 0,
                 "out_edges": [3], "in_edges": [1], "stats": ["+10 to Strength"],
                 "grant_passive_points": 0},
                {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 5, "name": "Small Jewel Socket", "kind": "jewel_socket",
                 "ascendancy_name": null, "class_start_index": null, "group_id": null,
                 "orbit": null, "orbit_index": null, "out_edges": [], "in_edges": [],
                 "stats": [], "grant_passive_points": 0},
                {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 3, "name": "Proxy", "kind": "normal", "ascendancy_name": null,
                 "class_start_index": null, "group_id": null, "orbit": null,
                 "orbit_index": null, "out_edges": [], "in_edges": [2], "stats": [],
                 "grant_passive_points": 0}
            ]
        }))?;
        let data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
            "timeless_index": {"size": 0, "size_notable": 0, "local_to_global": [], "nodes": [{"id": 1, "index": 0, "size": 0}]},
            "bases": [], "gems": [], "skills": [], "upstream_commit": "test", "game": game
        })))?;
        Ok(GameBundle {
            constants: pob_fixtures::constants(game)?,
            data,
            display: pob_fixtures::display(game)?,
            game,
            trees: BTreeMap::from([(tree.tree_version.clone(), tree.clone())]),
            tree,
        })
    }

    const POE2_XML: &str = "<PathOfBuilding2><Build level=\"12\" className=\"Sorceress\" \
        ascendClassName=\"Stormweaver\" mainSocketGroup=\"1\"/>\
        <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"\"/></Tree></PathOfBuilding2>";

    #[test]
    fn desktop_state_switches_games() {
        let state = test_state();
        let initial = state.status();
        assert!(initial.is_ok());
        assert_eq!(initial.map(|s| s.status.active_game), Ok(Game::Poe1));

        let switched = state.switch_game(Game::Poe2);
        assert_eq!(switched.map(|s| s.status.active_game), Ok(Game::Poe2));
    }

    #[test]
    fn import_build_switches_game_and_reports_metadata() {
        let state = test_state();
        let summary = state.import_build(POE2_XML);
        assert_eq!(
            summary,
            Ok(BuildImportSummary {
                game: Game::Poe2,
                class_name: Some("Sorceress".to_owned()),
                ascend_class_name: Some("Stormweaver".to_owned()),
                level: 12,
                evaluated: false,
                stats: BTreeMap::new(),
                warnings: Vec::new(),
            })
        );
        assert_eq!(state.status().map(|s| s.status.active_game), Ok(Game::Poe2));
    }

    #[test]
    fn import_build_rejects_invalid_input() {
        let state = test_state();
        let err = state.import_build("not a build");
        assert!(err.is_err_and(|message| message.contains("share code")));
        assert_eq!(state.status().map(|s| s.status.active_game), Ok(Game::Poe1));
    }

    #[test]
    fn load_game_data_reports_missing_files() {
        let state = test_state();
        let err = state.load_game_data(Game::Poe1, Path::new("/nonexistent/pobrs"));
        assert!(err.is_err());
    }

    #[test]
    fn new_state_starts_with_clean_level_one_poe1_build() -> TestResult {
        let view = test_state().build_view()?.ok_or("missing build view")?;
        assert_eq!(view.game, Game::Poe1);
        assert_eq!(view.class_name.as_deref(), Some("Marauder"));
        assert_eq!(view.level, 1);
        assert!(!view.session.is_dirty);
        Ok(())
    }

    #[test]
    fn build_view_reports_sections_without_game_data() -> TestResult {
        let state = test_state();
        state.import_build(POE1_XML)?;
        let view = state.build_view()?.ok_or("missing build view")?;

        assert_eq!(view.game, Game::Poe1);
        assert_eq!(view.class_name.as_deref(), Some("Marauder"));
        assert_eq!(view.level, 30);
        assert!(!view.evaluated);
        assert!(view.stats.is_empty());
        assert_eq!(view.allocated_nodes, vec![1, 2]);
        assert_eq!(view.notes, "Leveling notes");
        assert_eq!(view.skills.len(), 1);
        assert_eq!(view.skills[0].slot.as_deref(), Some("Weapon 1"));
        assert_eq!(view.skills[0].gems[0].name_spec, "Cleave");
        assert_eq!(view.skills[0].gems[0].quality, Some(5));
        assert_eq!(view.items.len(), 1);
        assert_eq!(view.items[0].slot, "Ring 1");
        assert_eq!(view.items[0].title, "Doom Bite — Steel Ring");
        assert!(view.items[0].raw.contains("+10 to Strength"));
        let config: Vec<_> = view
            .config
            .iter()
            .map(|c| (c.name.as_str(), c.value.as_str()))
            .collect();
        assert_eq!(
            config,
            vec![("enemyIsBoss", "Pinnacle"), ("usePowerCharges", "true")]
        );
        Ok(())
    }

    #[test]
    fn build_view_includes_calculated_stats_once_data_is_loaded() -> TestResult {
        let state = test_state();
        state.import_build(POE1_XML)?;
        state.lock()?.load_bundle(test_bundle_internal(Game::Poe1)?);
        let view = state.build_view()?.ok_or("missing build view")?;

        assert!(view.evaluated);
        assert!(view.stats.contains_key("Life"));
        Ok(())
    }

    /// A state whose saved builds directory is never created.
    pub(crate) fn test_state() -> DesktopState {
        DesktopState::new(
            std::env::temp_dir().join("pobrs-unused-builds"),
            std::env::temp_dir().join("pobrs-unused-settings.json"),
        )
    }

    pub(crate) fn loaded_state() -> Result<DesktopState, Box<dyn std::error::Error>> {
        let state = test_state();
        state.import_build(POE1_XML)?;
        state.lock()?.load_bundle(test_bundle_internal(Game::Poe1)?);
        Ok(state)
    }

    #[test]
    fn toggle_skill_group_and_gem_return_the_updated_view() -> TestResult {
        let state = loaded_state()?;
        let group = state.toggle_skill_group(0)?;
        assert!(!group.skills[0].enabled);
        let gem = state.toggle_gem(0, 0)?;
        assert!(!gem.skills[0].gems[0].enabled);
        assert!(state.toggle_gem(0, 5).is_err());
        assert!(state.toggle_skill_group(5).is_err());
        Ok(())
    }

    #[test]
    fn update_notes_returns_the_updated_view() -> TestResult {
        let state = loaded_state()?;
        assert_eq!(
            state.update_notes("New notes".to_owned())?.notes,
            "New notes"
        );
        assert_eq!(state.update_notes(String::new())?.notes, "");
        Ok(())
    }

    #[test]
    fn switch_game_starts_a_blank_build_only_for_the_other_game() -> TestResult {
        let state = loaded_state()?;
        state.switch_game(Game::Poe1)?;
        let same = state.build_view()?.ok_or("missing build view")?;
        assert_eq!((same.game, same.level), (Game::Poe1, 30));

        let status = state.switch_game(Game::Poe2)?;
        assert_eq!(status.status.active_game, Game::Poe2);
        let other = state.build_view()?.ok_or("missing build view")?;
        assert_eq!(other.game, Game::Poe2);
        assert_eq!(other.class_name.as_deref(), Some("Warrior"));
        assert_eq!(other.level, 1);
        assert!(!other.session.is_dirty);
        Ok(())
    }

    #[test]
    fn export_build_returns_xml_and_a_share_code_that_imports_back() -> TestResult {
        let state = loaded_state()?;
        state.toggle_passive_node(3, 0)?;
        let exported = state.export_build()?;
        assert!(exported.xml.starts_with("<PathOfBuilding>"));
        assert!(exported.xml.contains("nodes=\"1,2,3\""));

        let other = test_state();
        other.import_build(&exported.share_code)?;
        let view = other.build_view()?.ok_or("missing build view")?;
        assert_eq!(view.allocated_nodes, vec![1, 2, 3]);
        assert_eq!(view.notes, "Leveling notes");
        assert_eq!(view.skills[0].gems[0].name_spec, "Cleave");
        Ok(())
    }
}
