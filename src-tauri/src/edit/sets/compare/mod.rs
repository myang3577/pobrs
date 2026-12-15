//! Tauri commands of the Compare tab of upstream `CompareTab.lua`: the compared builds, their
//! sets, main skill, Calcs choices, and config, the copies to the active build, and the compare
//! power report.

use pob_app::{
    AppError, AppState, BuildDiff, CalcsSide, CalcsSkillTarget, ComparePowerCategories,
    ComparePowerReport, ComparedItemPlace, GroupGemStates, ItemDiffPreview, LoadoutSelection,
    SkillChoicesUpdate, SkillGroupUpdate, calcs_breakdown_differences, import_build_input,
};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::build_view::breakdown::{CalcsInspectView, calcs_inspect_view};
use crate::edit::config::ConfigValuePayload;
use crate::persist::saved_builds::evaluated_view;
use crate::{BuildView, DesktopState, run_blocking};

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

/// The compared builds and the calculated view of the one that the Compare tab shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct CompareView {
    /// Names of the compared builds, in the order of the "Compare with" list.
    pub(crate) labels: Vec<String>,
    /// 0-based position of the shown build. `None` when there is no compared build.
    pub(crate) active: Option<usize>,
    /// The shown build. `None` when there is no compared build.
    pub(crate) build: Option<BuildView>,
    /// What the shown build changes relative to the active build, without stats.
    pub(crate) diff: Option<BuildDiff>,
}

/// An edit of a compared build. The same edits of the active build have their own commands.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum ComparedEdit {
    /// Selects the tree spec, item set, skill set, or config set.
    Sets { selection: LoadoutSelection },
    /// Converts the active tree spec to another tree version.
    ConvertTreeSpec {
        version: String,
        keep_original: bool,
    },
    /// Selects the 1-based main socket group.
    MainSocketGroup { group: u32 },
    /// Selects the 1-based active skill of a skill group.
    MainActiveSkill {
        group_index: usize,
        active_skill: u32,
    },
    /// Changes the choices of the main skill.
    MainSkill { choices: SkillChoicesUpdate },
    /// Changes the choices of the Calcs view about a skill group.
    CalcsSkill {
        group_index: usize,
        active_skill: Option<u32>,
        choices: SkillChoicesUpdate,
    },
    /// Sets a config input of the active config set.
    Config {
        name: String,
        value: ConfigValuePayload,
    },
    /// Removes a config input of the active config set.
    RemoveConfig { name: String },
    /// Sets the bandit and the pantheon gods. `None` keeps a choice.
    CharacterChoices {
        bandit: Option<String>,
        pantheon_major: Option<String>,
        pantheon_minor: Option<String>,
    },
    /// Toggles one passive node of the active tree spec.
    ToggleNode { node_id: u32, weapon_set: u32 },
    /// Allocates passive nodes of the active tree spec.
    AllocateNodes { node_ids: Vec<u32>, weapon_set: u32 },
    /// Sets or clears the mastery effect of a passive node.
    SetMasteryEffect {
        node_id: u32,
        effect_id: Option<u32>,
    },
}

fn apply_edit(state: &mut AppState, edit: ComparedEdit) -> Result<(), AppError> {
    match edit {
        ComparedEdit::Sets { selection } => state.switch_loadout(selection).map(|_| ()),
        ComparedEdit::ConvertTreeSpec {
            version,
            keep_original,
        } => state.convert_tree_spec(&version, keep_original),
        ComparedEdit::MainSocketGroup { group } => state.set_main_socket_group(group),
        ComparedEdit::MainActiveSkill {
            group_index,
            active_skill,
        } => state.update_skill_group(
            group_index,
            SkillGroupUpdate {
                main_active_skill: Some(active_skill),
                ..SkillGroupUpdate::default()
            },
        ),
        ComparedEdit::MainSkill { choices } => state.update_main_skill_choices(&choices),
        ComparedEdit::CalcsSkill {
            group_index,
            active_skill,
            choices,
        } => state.update_calcs_skill_choices(group_index, active_skill, &choices),
        ComparedEdit::Config { name, value } => match value {
            ConfigValuePayload::Bool { value } => state.set_config_bool(name, value),
            ConfigValuePayload::Number { value } => state.set_config_number(name, value),
            ConfigValuePayload::Text { value } => state.set_config_text(&name, &value),
        },
        ComparedEdit::RemoveConfig { name } => state.remove_config_input(&name),
        ComparedEdit::CharacterChoices {
            bandit,
            pantheon_major,
            pantheon_minor,
        } => state.set_character_choices(
            bandit.as_deref(),
            pantheon_major.as_deref(),
            pantheon_minor.as_deref(),
        ),
        ComparedEdit::ToggleNode {
            node_id,
            weapon_set,
        } => state.toggle_passive_node(node_id, weapon_set).map(|_| ()),
        ComparedEdit::AllocateNodes {
            node_ids,
            weapon_set,
        } => state.allocate_passive_nodes(&node_ids, weapon_set),
        ComparedEdit::SetMasteryEffect { node_id, effect_id } => {
            state.set_mastery_effect(node_id, effect_id)
        }
    }
}

/// The name of a saved build in the "Compare with" list: its file name, as upstream shows it.
fn saved_label(name: &str) -> &str {
    let file = name.rsplit('/').next().unwrap_or(name);
    file.strip_suffix(".xml").unwrap_or(file)
}

impl DesktopState {
    /// The compared builds, with the shown build calculated outside the state lock.
    pub(crate) fn compare_view(&self) -> Result<CompareView, String> {
        let (list, shown) = {
            let state = self.lock()?;
            let list = state.compared_build_list();
            let shown = match list.active {
                Some(index) => {
                    let primary = state
                        .active_build()
                        .cloned()
                        .ok_or_else(|| AppError::NoActiveBuild.to_string())?;
                    let compared = state.compared_build(index).map_err(|err| err.to_string())?;
                    let doc = compared
                        .active_build()
                        .cloned()
                        .ok_or_else(|| AppError::NoActiveBuild.to_string())?;
                    let bundle = state
                        .bundle_shared(doc.game)
                        .ok_or_else(|| AppError::BundleNotLoaded(doc.game).to_string())?;
                    Some((primary, doc, bundle))
                }
                None => None,
            };
            (list, shown)
        };
        let (build, diff) = match shown {
            Some((primary, doc, bundle)) => (
                Some(evaluated_view(&doc, &bundle)?),
                Some(pob_core::compare::compare_builds(
                    &primary, &doc, None, None,
                )),
            ),
            None => (None, None),
        };
        Ok(CompareView {
            labels: list.labels,
            active: list.active,
            build,
            diff,
        })
    }

    fn compare_change(
        &self,
        change: impl FnOnce(&mut AppState) -> Result<(), AppError>,
    ) -> Result<CompareView, String> {
        change(&mut *self.lock()?).map_err(|err| err.to_string())?;
        self.compare_view()
    }

    pub(crate) fn add_compared_build(
        &self,
        input: &str,
        label: &str,
    ) -> Result<CompareView, String> {
        let doc = import_build_input(input).map_err(|err| err.to_string())?;
        self.compare_change(|state| state.add_compared_document(doc, label))
    }

    pub(crate) fn add_compared_saved_build(&self, name: &str) -> Result<CompareView, String> {
        let xml = self.builds.load(name).map_err(|err| err.to_string())?;
        self.add_compared_build(&xml, saved_label(name))
    }

    pub(crate) fn edit_compared_build(
        &self,
        index: usize,
        edit: ComparedEdit,
    ) -> Result<CompareView, String> {
        self.compare_change(|state| apply_edit(state.compared_build_mut(index)?, edit))
    }

    /// Calculates the compared build at `index` with the main skill of `target`.
    pub(crate) fn inspect_compared_calcs(
        &self,
        index: usize,
        target: &CalcsSkillTarget,
        cell: Option<&str>,
    ) -> Result<CalcsInspectView, String> {
        let state = self.lock()?;
        let compared = state.compared_build(index).map_err(|err| err.to_string())?;
        let doc = compared
            .active_build()
            .ok_or_else(|| AppError::NoActiveBuild.to_string())?;
        let bundle = compared
            .bundle(doc.game)
            .ok_or_else(|| AppError::BundleNotLoaded(doc.game).to_string())?;
        calcs_inspect_view(doc, bundle, target, cell)
    }

    /// The cells of the Calcs rows that show the same value for the active build and the
    /// compared build at `index` but whose modifiers or stat breakdowns differ.
    pub(crate) fn compare_calcs_differences(
        &self,
        index: usize,
        primary: &CalcsSkillTarget,
        compared: &CalcsSkillTarget,
    ) -> Result<Vec<String>, String> {
        let (own, other, bundle) = {
            let state = self.lock()?;
            let own = state
                .active_build()
                .cloned()
                .ok_or_else(|| AppError::NoActiveBuild.to_string())?;
            let session = state.compared_build(index).map_err(|err| err.to_string())?;
            let other = session
                .active_build()
                .cloned()
                .ok_or_else(|| AppError::NoActiveBuild.to_string())?;
            let bundle = state
                .bundle_shared(own.game)
                .ok_or_else(|| AppError::BundleNotLoaded(own.game).to_string())?;
            (own, other, bundle)
        };
        let side = |doc, target| CalcsSide { doc, target };
        calcs_breakdown_differences(&bundle, side(&own, primary), side(&other, compared))
            .map(|cells| cells.into_iter().collect())
            .map_err(|err| err.to_string())
    }

    /// Calculates the compare power report outside the state lock.
    pub(crate) fn compare_power_report(
        &self,
        index: usize,
        stat: &str,
        categories: ComparePowerCategories,
    ) -> Result<ComparePowerReport, String> {
        let snapshot = self
            .lock()?
            .compare_power_snapshot(index)
            .map_err(|err| err.to_string())?;
        snapshot
            .compute(stat, categories)
            .map_err(|err| err.to_string())
    }
}

#[tauri::command]
pub(crate) async fn get_compare_view(
    state: State<'_, DesktopState>,
) -> Result<CompareView, String> {
    run_blocking(state, DesktopState::compare_view).await
}

#[tauri::command]
pub(crate) async fn add_compared_build(
    input: String,
    label: String,
    state: State<'_, DesktopState>,
) -> Result<CompareView, String> {
    run_blocking(state, move |desktop| {
        desktop.add_compared_build(&input, &label)
    })
    .await
}

#[tauri::command]
pub(crate) async fn add_compared_saved_build(
    name: String,
    state: State<'_, DesktopState>,
) -> Result<CompareView, String> {
    run_blocking(state, move |desktop| {
        desktop.add_compared_saved_build(&name)
    })
    .await
}

#[tauri::command]
pub(crate) async fn remove_compared_build(
    index: usize,
    state: State<'_, DesktopState>,
) -> Result<CompareView, String> {
    run_blocking(state, move |desktop| {
        desktop.compare_change(|session| session.remove_compared_build(index))
    })
    .await
}

#[tauri::command]
pub(crate) async fn select_compared_build(
    index: usize,
    state: State<'_, DesktopState>,
) -> Result<CompareView, String> {
    run_blocking(state, move |desktop| {
        desktop.compare_change(|session| session.select_compared_build(index))
    })
    .await
}

#[tauri::command]
pub(crate) async fn edit_compared_build(
    index: usize,
    edit: ComparedEdit,
    state: State<'_, DesktopState>,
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
    state: State<'_, DesktopState>,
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
    state: State<'_, DesktopState>,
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
    state: State<'_, DesktopState>,
) -> Result<ItemDiffPreview, String> {
    run_blocking(state, move |desktop| {
        desktop
            .lock()?
            .preview_compared_item(index, &place)
            .map_err(|err| err.to_string())
    })
    .await
}

/// The gem states and the skill effects of skill group `group_index` of the compared build at
/// `index`, for the support highlight of the Skills view.
#[tauri::command]
pub(crate) async fn compared_group_gem_states(
    index: usize,
    group_index: usize,
    state: State<'_, DesktopState>,
) -> Result<GroupGemStates, String> {
    run_blocking(state, move |desktop| {
        desktop
            .lock()?
            .compared_build(index)
            .and_then(|compared| compared.skill_group_gem_states(group_index))
            .map_err(|err| err.to_string())
    })
    .await
}

#[tauri::command]
pub(crate) async fn copy_compared_spec(
    index: usize,
    activate: bool,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.edit(|session| session.copy_compared_spec(index, activate))
    })
    .await
}

#[tauri::command]
pub(crate) async fn copy_compared_item(
    index: usize,
    place: ComparedItemPlace,
    equip: bool,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.edit(|session| session.copy_compared_item(index, &place, equip))
    })
    .await
}

#[tauri::command]
pub(crate) async fn copy_compared_config(
    index: usize,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.edit(|session| session.copy_compared_config(index))
    })
    .await
}

#[tauri::command]
pub(crate) async fn compare_power_report(
    index: usize,
    stat: String,
    categories: ComparePowerCategories,
    state: State<'_, DesktopState>,
) -> Result<ComparePowerReport, String> {
    run_blocking(state, move |desktop| {
        desktop.compare_power_report(index, &stat, categories)
    })
    .await
}

#[cfg(test)]
mod tests;
