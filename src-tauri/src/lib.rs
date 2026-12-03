//! Tauri v2 desktop backend for `pobrs`.

use std::sync::Mutex;

use pob_app::{AppSession, AppStatus};
use pob_core::Game;
use tauri::State;

/// Shared desktop application state managed by Tauri.
#[derive(Debug, Default)]
pub struct DesktopState {
    session: Mutex<AppSession>,
}

impl DesktopState {
    /// Creates a new desktop state initialized to Path of Exile 1.
    #[must_use]
    pub fn new() -> Self {
        Self {
            session: Mutex::new(AppSession::new()),
        }
    }

    fn status(&self) -> Result<AppStatus, String> {
        let guard = self
            .session
            .lock()
            .map_err(|_| "application session lock poisoned".to_owned())?;
        Ok(guard.status())
    }

    fn switch_game(&self, game: Game) -> Result<AppStatus, String> {
        let mut guard = self
            .session
            .lock()
            .map_err(|_| "application session lock poisoned".to_owned())?;
        Ok(guard.switch_game(game))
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

/// Starts the Tauri desktop runtime.
///
/// # Errors
///
/// Returns an error if Tauri fails to initialize or run the application window.
pub fn run() -> Result<(), tauri::Error> {
    tauri::Builder::default()
        .manage(DesktopState::new())
        .invoke_handler(tauri::generate_handler![get_app_status, switch_game])
        .run(tauri::generate_context!())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_state_switches_games() {
        let state = DesktopState::new();
        let initial = state.status();
        assert!(initial.is_ok());
        assert_eq!(initial.map(|s| s.active_game), Ok(Game::Poe1));

        let switched = state.switch_game(Game::Poe2);
        assert_eq!(switched.map(|s| s.active_game), Ok(Game::Poe2));
    }
}
