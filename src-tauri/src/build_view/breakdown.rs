//! Tauri command for querying opt-in modifier breakdowns of calculated stats.

use pob_app::StatBreakdown;
use tauri::State;

use crate::{DesktopState, run_blocking};

impl DesktopState {
    pub(crate) fn stat_breakdown(&self, stat: &str) -> Result<Option<StatBreakdown>, String> {
        let state = self.lock()?;
        let Some(doc) = state.active_build() else {
            return Ok(None);
        };
        let Some(bundle) = state.bundle(doc.game) else {
            return Ok(None);
        };
        pob_app::stat_breakdown(doc, bundle, stat).map_err(|err| err.to_string())
    }
}

/// Returns the modifier breakdown of one calculated `mainOutput` stat for the active build.
#[tauri::command]
pub(crate) async fn get_stat_breakdown(
    stat: String,
    state: State<'_, DesktopState>,
) -> Result<Option<StatBreakdown>, String> {
    run_blocking(state, move |desktop| desktop.stat_breakdown(&stat)).await
}
