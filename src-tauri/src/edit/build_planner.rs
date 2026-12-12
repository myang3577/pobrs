//! Tauri commands of the notes and the setting that the build planner file of `PoE` 2 reads.

use pob_app::{PlannerNote, PlannerNoteTarget};
use tauri::State;

use crate::{BuildView, DesktopState, run_blocking};

/// The note of `target`, with the generated text of the item in a slot.
#[tauri::command]
pub(crate) async fn build_planner_note(
    target: PlannerNoteTarget,
    state: State<'_, DesktopState>,
) -> Result<PlannerNote, String> {
    run_blocking(state, move |desktop| {
        desktop
            .lock()?
            .build_planner_note(&target)
            .map_err(|err| err.to_string())
    })
    .await
}

/// Sets the note of `target`. An empty note removes it.
#[tauri::command]
pub(crate) async fn set_build_planner_note(
    target: PlannerNoteTarget,
    note: String,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.edit(|app| app.set_build_planner_note(&target, note))
    })
    .await
}

/// Sets whether an item slot without a note gets generated item text.
#[tauri::command]
pub(crate) async fn set_build_planner_generated_item_text(
    on: bool,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.edit(|app| app.set_build_planner_generated_item_text(on))
    })
    .await
}
