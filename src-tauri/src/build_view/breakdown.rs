use pob_workbench::Workbench;

use crate::run_blocking;
use pob_app::{CalcsSkillTarget, CellBreakdownView, StatBreakdown};
use pob_workbench::views::breakdown::CalcsInspectView;
use tauri::State;

/// Returns the modifier breakdown of one calculated `mainOutput` stat for the active build. A
/// `target` calculates the stat with another main skill without changing the build.
#[tauri::command]
pub(crate) async fn get_stat_breakdown(
    stat: String,
    target: Option<CalcsSkillTarget>,
    state: State<'_, Workbench>,
) -> Result<Option<StatBreakdown>, String> {
    let target = target.unwrap_or_default();
    run_blocking(state, move |desktop| desktop.stat_breakdown(&stat, &target)).await
}

/// Returns the breakdown that the sidebar shows for the stat with the breakdown `key`.
#[tauri::command]
pub(crate) async fn get_sidebar_breakdown(
    key: String,
    state: State<'_, Workbench>,
) -> Result<Option<CellBreakdownView>, String> {
    run_blocking(state, move |desktop| desktop.sidebar_breakdown(&key)).await
}

/// Calculates the active build with the main skill of `target` without changing the build.
#[tauri::command]
pub(crate) async fn inspect_calcs(
    target: CalcsSkillTarget,
    cell: Option<String>,
    state: State<'_, Workbench>,
) -> Result<CalcsInspectView, String> {
    run_blocking(state, move |desktop| {
        desktop.inspect_calcs(&target, cell.as_deref())
    })
    .await
}
