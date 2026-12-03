//! Tauri v2 desktop backend for `pobrs`.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use pob_app::{AppState, AppStatus, BuildImport, GameBundle};
use pob_core::Game;
use serde::Serialize;
use tauri::State;

/// Stats shown in the build summary after an import.
const HEADLINE_STATS: [&str; 11] = [
    "Life",
    "Mana",
    "EnergyShield",
    "Spirit",
    "Armour",
    "Evasion",
    "FireResist",
    "ColdResist",
    "LightningResist",
    "ChaosResist",
    "TotalDPS",
];

/// Metadata and key stats of an imported build.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BuildImportSummary {
    /// Game of the build. The active game switches to it.
    pub game: Game,
    /// Class name.
    pub class_name: Option<String>,
    /// Ascendancy name.
    pub ascend_class_name: Option<String>,
    /// Character level.
    pub level: u32,
    /// Whether the build was calculated. `false` when no game data is loaded for the game.
    pub evaluated: bool,
    /// Headline stats that the calculation produced.
    pub stats: BTreeMap<String, f64>,
    /// Messages about input that the calculation could not use.
    pub warnings: Vec<String>,
}

impl From<BuildImport> for BuildImportSummary {
    fn from(import: BuildImport) -> Self {
        let evaluated = import.output.is_some();
        let (stats, warnings) = import.output.map_or_else(Default::default, |output| {
            let stats = HEADLINE_STATS
                .iter()
                .filter_map(|&name| Some((name.to_owned(), output.stat(name)?)))
                .collect();
            (stats, output.warnings)
        });
        Self {
            game: import.summary.game,
            class_name: import.summary.class_name,
            ascend_class_name: import.summary.ascend_class_name,
            level: import.summary.level,
            evaluated,
            stats,
            warnings,
        }
    }
}

/// Shared desktop application state managed by Tauri.
#[derive(Debug, Default)]
pub struct DesktopState {
    session: Mutex<AppState>,
}

impl DesktopState {
    /// Creates a new desktop state initialized to Path of Exile 1.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> Result<MutexGuard<'_, AppState>, String> {
        self.session
            .lock()
            .map_err(|_| "application session lock poisoned".to_owned())
    }

    fn status(&self) -> Result<AppStatus, String> {
        Ok(self.lock()?.status())
    }

    fn switch_game(&self, game: Game) -> Result<AppStatus, String> {
        Ok(self.lock()?.switch_game(game))
    }

    fn import_build(&self, input: &str) -> Result<BuildImportSummary, String> {
        let import = self
            .lock()?
            .import_build(input)
            .map_err(|err| err.to_string())?;
        Ok(import.into())
    }

    fn load_game_data(&self, game: Game, dir: &Path) -> Result<AppStatus, String> {
        // Load before locking: reading the data files is slow.
        let bundle = GameBundle::load_from_dir(game, dir).map_err(|err| err.to_string())?;
        let mut state = self.lock()?;
        state.load_bundle(bundle);
        Ok(state.status())
    }
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri command handlers receive State<'_, T> by value."
)]
#[tauri::command]
fn get_app_status(state: State<'_, DesktopState>) -> Result<AppStatus, String> {
    state.status()
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri command handlers receive State<'_, T> by value."
)]
#[tauri::command]
fn switch_game(game: Game, state: State<'_, DesktopState>) -> Result<AppStatus, String> {
    state.switch_game(game)
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri command handlers receive State<'_, T> by value."
)]
#[tauri::command]
fn import_build(
    input: String,
    state: State<'_, DesktopState>,
) -> Result<BuildImportSummary, String> {
    state.import_build(&input)
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri command handlers receive State<'_, T> by value."
)]
#[tauri::command]
fn load_game_data(
    game: Game,
    dir: String,
    state: State<'_, DesktopState>,
) -> Result<AppStatus, String> {
    state.load_game_data(game, Path::new(&dir))
}

/// Starts the Tauri desktop runtime.
///
/// # Errors
///
/// Returns an error if Tauri fails to initialize or run the application window.
pub fn run() -> Result<(), tauri::Error> {
    tauri::Builder::default()
        .manage(DesktopState::new())
        .invoke_handler(tauri::generate_handler![
            get_app_status,
            switch_game,
            import_build,
            load_game_data
        ])
        .run(tauri::generate_context!())
}

#[cfg(test)]
mod tests {
    use super::*;

    const POE2_XML: &str = "<PathOfBuilding2><Build level=\"12\" className=\"Sorceress\" \
        ascendClassName=\"Stormweaver\" mainSocketGroup=\"1\"/>\
        <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"\"/></Tree></PathOfBuilding2>";

    #[test]
    fn desktop_state_switches_games() {
        let state = DesktopState::new();
        let initial = state.status();
        assert!(initial.is_ok());
        assert_eq!(initial.map(|s| s.active_game), Ok(Game::Poe1));

        let switched = state.switch_game(Game::Poe2);
        assert_eq!(switched.map(|s| s.active_game), Ok(Game::Poe2));
    }

    #[test]
    fn import_build_switches_game_and_reports_metadata() {
        let state = DesktopState::new();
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
        assert_eq!(state.status().map(|s| s.active_game), Ok(Game::Poe2));
    }

    #[test]
    fn import_build_rejects_invalid_input() {
        let state = DesktopState::new();
        let err = state.import_build("not a build");
        assert!(err.is_err_and(|message| message.contains("share code")));
        assert_eq!(state.status().map(|s| s.active_game), Ok(Game::Poe1));
    }

    #[test]
    fn load_game_data_reports_missing_files() {
        let state = DesktopState::new();
        let err = state.load_game_data(Game::Poe1, Path::new("/nonexistent/pobrs"));
        assert!(err.is_err());
    }
}
