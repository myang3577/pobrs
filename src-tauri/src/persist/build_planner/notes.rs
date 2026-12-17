use pob_workbench::{BuildView, Workbench};

use crate::run_blocking;
use pob_app::{PlannerNote, PlannerNoteTarget};
use tauri::State;

/// The note of `target`, with the generated text of the item in a slot.
#[tauri::command]
pub(crate) async fn build_planner_note(
    target: PlannerNoteTarget,
    state: State<'_, Workbench>,
) -> Result<PlannerNote, String> {
    run_blocking(state, move |desktop| desktop.build_planner_note(&target)).await
}

/// Sets the note of `target`. An empty note removes it.
#[tauri::command]
pub(crate) async fn set_build_planner_note(
    target: PlannerNoteTarget,
    note: String,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.set_build_planner_note(&target, note)
    })
    .await
}

/// Sets whether an item slot without a note gets generated item text.
#[tauri::command]
pub(crate) async fn set_build_planner_generated_item_text(
    on: bool,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.set_build_planner_generated_item_text(on)
    })
    .await
}
