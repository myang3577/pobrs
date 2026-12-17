use pob_workbench::{BuildView, Workbench};

/// Makes the handler of the given commands and of the commands of the Compare tab.
macro_rules! with_compare_commands {
    ($($command:tt)*) => {
        edit::items::affixes::with_affix_commands![
            $($command)*
            edit::sets::compare::get_compare_view,
            edit::sets::compare::add_compared_build,
            edit::sets::compare::add_compared_saved_build,
            edit::sets::compare::remove_compared_build,
            edit::sets::compare::select_compared_build,
            edit::sets::compare::edit_compared_build,
            edit::sets::compare::inspect_compared_calcs,
            edit::sets::compare::compare_calcs_differences,
            edit::sets::compare::preview_compared_item,
            edit::sets::compare::compared_group_gem_states,
            edit::sets::compare::copy_compared_spec,
            edit::sets::compare::copy_compared_item,
            edit::sets::compare::copy_compared_config,
            edit::sets::compare::compare_power_report,
        ]
    };
}
pub(crate) use with_compare_commands;

use crate::run_blocking;
use pob_app::{
    CalcsSkillTarget, CancelToken, ComparePowerCategories, ComparePowerReport, ComparedItemPlace,
    GroupGemStates, ItemDiffPreview,
};
use pob_workbench::edit::sets::compare::CompareView;
use pob_workbench::edit::sets::compare::ComparedEdit;
use pob_workbench::views::breakdown::CalcsInspectView;
use tauri::State;

#[tauri::command]
pub(crate) async fn get_compare_view(state: State<'_, Workbench>) -> Result<CompareView, String> {
    run_blocking(state, Workbench::compare_view).await
}

#[tauri::command]
pub(crate) async fn add_compared_build(
    input: String,
    label: String,
    state: State<'_, Workbench>,
) -> Result<CompareView, String> {
    run_blocking(state, move |desktop| {
        desktop.add_compared_build(&input, &label)
    })
    .await
}

#[tauri::command]
pub(crate) async fn add_compared_saved_build(
    name: String,
    state: State<'_, Workbench>,
) -> Result<CompareView, String> {
    run_blocking(state, move |desktop| {
        desktop.add_compared_saved_build(&name)
    })
    .await
}

#[tauri::command]
pub(crate) async fn remove_compared_build(
    index: usize,
    state: State<'_, Workbench>,
) -> Result<CompareView, String> {
    run_blocking(state, move |desktop| desktop.remove_compared_build(index)).await
}

#[tauri::command]
pub(crate) async fn select_compared_build(
    index: usize,
    state: State<'_, Workbench>,
) -> Result<CompareView, String> {
    run_blocking(state, move |desktop| desktop.select_compared_build(index)).await
}

#[tauri::command]
pub(crate) async fn edit_compared_build(
    index: usize,
    edit: ComparedEdit,
    state: State<'_, Workbench>,
) -> Result<CompareView, String> {
    run_blocking(state, move |desktop| {
        desktop.edit_compared_build(index, edit)
    })
    .await
}

#[tauri::command]
pub(crate) async fn inspect_compared_calcs(
    index: usize,
    target: CalcsSkillTarget,
    cell: Option<String>,
    state: State<'_, Workbench>,
) -> Result<CalcsInspectView, String> {
    run_blocking(state, move |desktop| {
        desktop.inspect_compared_calcs(index, &target, cell.as_deref())
    })
    .await
}

#[tauri::command]
pub(crate) async fn compare_calcs_differences(
    index: usize,
    primary: CalcsSkillTarget,
    compared: CalcsSkillTarget,
    state: State<'_, Workbench>,
) -> Result<Vec<String>, String> {
    run_blocking(state, move |desktop| {
        desktop.compare_calcs_differences(index, &primary, &compared)
    })
    .await
}

#[tauri::command]
pub(crate) async fn preview_compared_item(
    index: usize,
    place: ComparedItemPlace,
    state: State<'_, Workbench>,
) -> Result<ItemDiffPreview, String> {
    run_blocking(state, move |desktop| {
        desktop.preview_compared_item(index, &place)
    })
    .await
}

/// The gem states and the skill effects of skill group `group_index` of the compared build at
/// `index`, for the support highlight of the Skills view.
#[tauri::command]
pub(crate) async fn compared_group_gem_states(
    index: usize,
    group_index: usize,
    state: State<'_, Workbench>,
) -> Result<GroupGemStates, String> {
    run_blocking(state, move |desktop| {
        desktop.compared_group_gem_states(index, group_index)
    })
    .await
}

#[tauri::command]
pub(crate) async fn copy_compared_spec(
    index: usize,
    activate: bool,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.copy_compared_spec(index, activate)
    })
    .await
}

#[tauri::command]
pub(crate) async fn copy_compared_item(
    index: usize,
    place: ComparedItemPlace,
    equip: bool,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.copy_compared_item(index, &place, equip)
    })
    .await
}

#[tauri::command]
pub(crate) async fn copy_compared_config(
    index: usize,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.copy_compared_config(index)).await
}

#[tauri::command]
pub(crate) async fn compare_power_report(
    index: usize,
    stat: String,
    categories: ComparePowerCategories,
    state: State<'_, Workbench>,
) -> Result<ComparePowerReport, String> {
    run_blocking(state, move |desktop| {
        desktop.compare_power_report(index, &stat, categories, &CancelToken::new())
    })
    .await
}
