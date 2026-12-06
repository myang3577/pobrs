//! Tauri v2 desktop backend for `pobrs`.

mod base_items;
mod build_view;
mod edit;
mod gems;
mod import_summary;
mod persist;
mod tree_view;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use persist::saved_builds;
use persist::settings::{DesktopStatus, SettingsStore};
use pob_app::{AppState, SavedBuildsStore, UnifiedCalcOutput, evaluate_build};
use pob_core::Game;
use tauri::{Manager, State};

pub use build_view::BuildView;
pub use edit::{ConfigValuePayload, ExportedBuild};
pub use import_summary::BuildImportSummary;
pub use tree_view::TreeGraphView;

/// Shared desktop application state managed by Tauri.
#[derive(Debug, Clone)]
pub struct DesktopState {
    session: Arc<Mutex<AppState>>,
    builds: SavedBuildsStore,
    settings: SettingsStore,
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

/// Builds the UI view of the active build using an already-calculated output.
fn view_with_output(state: &AppState, output: Option<UnifiedCalcOutput>) -> Option<BuildView> {
    let doc = state.active_build()?;
    Some(build_view::build_view(
        doc,
        state.active_tree(),
        state.bundle(doc.game).map(|bundle| &bundle.data),
        output,
        state.allocation_counts(),
        state.can_undo(),
        state.can_redo(),
    ))
}

/// Calculates the active build, if the game data is loaded, and builds its UI view.
fn view_of(state: &AppState) -> Result<Option<BuildView>, String> {
    let Some(doc) = state.active_build() else {
        return Ok(None);
    };
    let output = state
        .bundle(doc.game)
        .map(|bundle| evaluate_build(doc, bundle))
        .transpose()
        .map_err(|err| err.to_string())?;
    Ok(view_with_output(state, output))
}

impl DesktopState {
    /// Creates a new desktop state initialized to Path of Exile 1. Saved builds live in
    /// `builds_dir`. Settings live in the file `settings_path`.
    #[must_use]
    pub fn new(builds_dir: PathBuf, settings_path: PathBuf) -> Self {
        Self {
            session: Arc::default(),
            builds: SavedBuildsStore::new(builds_dir),
            settings: SettingsStore::open(settings_path),
        }
    }

    fn lock(&self) -> Result<MutexGuard<'_, AppState>, String> {
        self.session
            .lock()
            .map_err(|_| "application session lock poisoned".to_owned())
    }

    fn import_build(&self, input: &str) -> Result<BuildImportSummary, String> {
        let import = self
            .lock()?
            .import_build(input)
            .map_err(|err| err.to_string())?;
        Ok(import.into())
    }

    fn build_view(&self) -> Result<Option<BuildView>, String> {
        view_of(&*self.lock()?)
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
async fn import_build(
    input: String,
    state: State<'_, DesktopState>,
) -> Result<BuildImportSummary, String> {
    run_blocking(state, move |desktop| desktop.import_build(&input)).await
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

/// Starts the Tauri desktop runtime.
///
/// # Errors
///
/// Returns an error if Tauri fails to initialize or run the application window.
pub fn run() -> Result<(), tauri::Error> {
    tauri::Builder::default()
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let state = DesktopState::new(data_dir.join("builds"), data_dir.join("settings.json"));
            state.restore_data_dirs();
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_app_status,
            switch_game,
            import_build,
            load_game_data,
            get_build_view,
            tree_view::get_tree_viewport_data,
            base_items::list_base_items,
            base_items::list_uniques,
            gems::list_gems,
            edit::toggle_passive_node,
            edit::preview_node_toggle,
            edit::allocate_passive_nodes,
            edit::set_mastery_effect,
            edit::jewels::set_tree_jewel,
            edit::preview_nodes_allocation,
            edit::new_build,
            edit::set_build_header,
            edit::set_character_choices,
            edit::sets::set_active_spec,
            edit::sets::set_active_item_set,
            edit::sets::set_weapon_swap,
            edit::sets::set_active_skill_set,
            edit::sets::set_active_config_set,
            edit::sets::create_set,
            edit::sets::duplicate_set,
            edit::sets::rename_set,
            edit::sets::delete_set,
            edit::set_main_socket_group,
            edit::equip_custom_item,
            edit::update_item_text,
            edit::unequip_slot,
            edit::toggle_flask,
            edit::items::preview_equip_item,
            edit::items::add_item,
            edit::items::update_item_by_id,
            edit::items::delete_item,
            edit::add_skill_group,
            edit::remove_skill_group,
            edit::add_gem,
            edit::remove_gem,
            edit::skills::update_gem,
            edit::skills::update_skill_group,
            edit::set_skill_group_full_dps,
            edit::set_gem_skill_part,
            edit::set_imbued_support,
            edit::toggle_skill_group,
            edit::toggle_gem,
            edit::set_config_input,
            edit::update_notes,
            edit::undo_build,
            edit::redo_build,
            edit::export_build,
            saved_builds::list_saved_builds,
            saved_builds::save_build,
            saved_builds::load_saved_build,
            saved_builds::delete_saved_build
        ])
        .run(tauri::generate_context!())
}

#[cfg(test)]
mod base_items_tests;
#[cfg(test)]
mod edit_tests;
#[cfg(test)]
mod gems_tests;

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::json;

    use pob_app::GameBundle;

    use super::*;
    use crate::build_view::ConfigKind;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    const POE1_XML: &str = "<PathOfBuilding><Build level=\"30\" className=\"Marauder\" \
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

    pub(super) fn test_bundle_internal(
        game: Game,
    ) -> Result<GameBundle, Box<dyn std::error::Error>> {
        let tree: pob_data_gen::tree::PassiveTreeData = serde_json::from_value(json!({
            "game": game, "tree_version": "test", "upstream_commit": "test",
            "classes": [{"id": 1, "name": "Marauder", "base_str": 20, "base_dex": 10,
                         "base_int": 10, "start_node": 1, "ascendancies": [
                             {"id": "Juggernaut", "name": "Juggernaut"},
                             {"id": "Berserker", "name": "Berserker"}
                         ]}],
            "groups": [{"id": 7, "x": 100.0, "y": 200.0, "orbits": [0, 1], "nodes": [1, 2]}],
            "nodes": [
                {"id": 1, "name": "Start", "kind": "class_start", "ascendancy_name": null,
                 "class_start_index": null, "group_id": 7, "orbit": 0, "orbit_index": 0,
                 "out_edges": [2], "in_edges": [], "stats": [], "grant_passive_points": 0},
                {"id": 2, "name": "Brute", "kind": "notable", "ascendancy_name": null,
                 "class_start_index": null, "group_id": 7, "orbit": 1, "orbit_index": 0,
                 "out_edges": [3], "in_edges": [1], "stats": ["+10 to Strength"],
                 "grant_passive_points": 0},
                {"id": 5, "name": "Small Jewel Socket", "kind": "jewel_socket",
                 "ascendancy_name": null, "class_start_index": null, "group_id": null,
                 "orbit": null, "orbit_index": null, "out_edges": [], "in_edges": [],
                 "stats": [], "grant_passive_points": 0},
                {"id": 3, "name": "Proxy", "kind": "normal", "ascendancy_name": null,
                 "class_start_index": null, "group_id": null, "orbit": null,
                 "orbit_index": null, "out_edges": [], "in_edges": [2], "stats": [],
                 "grant_passive_points": 0}
            ]
        }))?;
        let data = serde_json::from_value(json!({
            "bases": [], "gems": [], "skills": [], "upstream_commit": "test", "game": game
        }))?;
        Ok(GameBundle {
            constants: None,
            data,
            game,
            trees: BTreeMap::from([("test".to_owned(), tree.clone())]),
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
    fn build_view_is_none_without_build() {
        assert_eq!(test_state().build_view(), Ok(None));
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

    #[test]
    fn tree_viewport_data_requires_loaded_bundle() -> TestResult {
        let state = test_state();
        assert_eq!(state.tree_viewport_data(Game::Poe1), Ok(None));

        state.lock()?.load_bundle(test_bundle_internal(Game::Poe1)?);
        assert_eq!(state.tree_viewport_data(Game::Poe2), Ok(None));
        assert!(state.tree_viewport_data(Game::Poe1)?.is_some());
        Ok(())
    }

    #[test]
    fn tree_viewport_data_positions_nodes_and_skips_proxy_nodes() -> TestResult {
        let state = test_state();
        state.lock()?.load_bundle(test_bundle_internal(Game::Poe1)?);
        let graph = state
            .tree_viewport_data(Game::Poe1)?
            .ok_or("missing tree graph")?;

        assert_eq!(graph.version, "test");
        let ids: Vec<u32> = graph.nodes.iter().map(|n| n.id).collect();
        assert_eq!(ids, vec![1, 2]);
        assert_eq!(graph.edges, vec![[1, 2]]);
        // Orbit 0 sits on the group centre. Orbit 1 index 0 is straight up (smaller y).
        assert_eq!((graph.nodes[0].x, graph.nodes[0].y), (100.0, 200.0));
        assert!((graph.nodes[1].x - 100.0).abs() < 1e-9);
        assert!((graph.nodes[1].y - 118.0).abs() < 1e-9);
        assert_eq!(graph.nodes[1].stats, vec!["+10 to Strength".to_owned()]);
        Ok(())
    }

    /// A state whose saved builds directory is never created.
    pub(super) fn test_state() -> DesktopState {
        DesktopState::new(
            std::env::temp_dir().join("pobrs-unused-builds"),
            std::env::temp_dir().join("pobrs-unused-settings.json"),
        )
    }

    pub(super) fn loaded_state() -> Result<DesktopState, Box<dyn std::error::Error>> {
        let state = test_state();
        state.import_build(POE1_XML)?;
        state.lock()?.load_bundle(test_bundle_internal(Game::Poe1)?);
        Ok(state)
    }

    #[test]
    fn toggle_passive_node_updates_allocation_and_stats() -> TestResult {
        let state = loaded_state()?;
        let before = state.build_view()?.ok_or("missing build view")?;
        assert_eq!(before.allocated_nodes, vec![1, 2]);

        let added = state.toggle_passive_node(3)?;
        assert_eq!(added.allocated_nodes, vec![1, 2, 3]);
        assert!(added.evaluated);

        let removed = state.toggle_passive_node(2)?;
        assert_eq!(
            removed.allocated_nodes,
            vec![1],
            "node 3 loses its link and goes too"
        );
        assert!(
            state
                .toggle_passive_node(1)
                .is_err_and(|e| e.contains("start"))
        );
        assert!(
            state
                .toggle_passive_node(99)
                .is_err_and(|e| e.contains("99"))
        );
        Ok(())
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
    fn set_config_input_updates_and_appends_inputs() -> TestResult {
        let state = loaded_state()?;
        let view = state.set_config_input(
            "usePowerCharges".to_owned(),
            ConfigValuePayload::Bool { value: false },
        )?;
        let view = state
            .set_config_input(
                "enemyLevel".to_owned(),
                ConfigValuePayload::Number { value: 84.0 },
            )
            .map(|new| (view, new))?;
        let config = |view: &BuildView| -> Vec<(String, ConfigKind, String)> {
            view.config
                .iter()
                .map(|c| (c.name.clone(), c.kind, c.value.clone()))
                .collect()
        };
        assert_eq!(
            config(&view.0)[1],
            (
                "usePowerCharges".to_owned(),
                ConfigKind::Bool,
                "false".to_owned()
            )
        );
        assert_eq!(
            config(&view.1)[2],
            ("enemyLevel".to_owned(), ConfigKind::Number, "84".to_owned())
        );
        assert!(
            state
                .set_config_input(
                    "x".to_owned(),
                    ConfigValuePayload::Number { value: f64::NAN }
                )
                .is_err()
        );
        Ok(())
    }

    #[test]
    fn config_payload_deserializes_from_ui_json() -> TestResult {
        let bool_value: ConfigValuePayload =
            serde_json::from_value(json!({"type": "bool", "value": true}))?;
        let number: ConfigValuePayload =
            serde_json::from_value(json!({"type": "number", "value": 2.5}))?;
        assert_eq!(bool_value, ConfigValuePayload::Bool { value: true });
        assert_eq!(number, ConfigValuePayload::Number { value: 2.5 });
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
    fn edits_need_an_active_build() {
        let state = test_state();
        assert!(
            state
                .toggle_passive_node(1)
                .is_err_and(|e| e.contains("no build"))
        );
        assert!(state.update_notes(String::new()).is_err());
        assert!(state.export_build().is_err());
    }

    #[test]
    fn export_build_returns_xml_and_a_share_code_that_imports_back() -> TestResult {
        let state = loaded_state()?;
        state.toggle_passive_node(3)?;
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
