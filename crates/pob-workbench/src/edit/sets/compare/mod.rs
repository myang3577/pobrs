//! The Compare tab of upstream `CompareTab.lua`: the compared builds, their
//! sets, main skill, Calcs choices, and config, the copies to the active build, and the compare
//! power report.

use crate::WorkbenchError;
use pob_app::{
    AppError, AppState, BuildDiff, CalcsSide, CalcsSkillTarget, CancelToken,
    ComparePowerCategories, ComparePowerReport, ComparedItemPlace, GroupGemStates, ItemDiffPreview,
    LoadoutSelection, SkillChoicesUpdate, SkillGroupUpdate, calcs_breakdown_differences,
    import_build_input,
};

use serde::{Deserialize, Serialize};

use crate::edit::config::ConfigValue;
use crate::library::saved_builds::evaluated_view;
use crate::views::breakdown::{CalcsInspectView, calcs_inspect_view};
use crate::{BuildView, Workbench};

/// The compared builds and the calculated view of the one that the Compare tab shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CompareView {
    /// Names of the compared builds, in the order of the "Compare with" list.
    pub labels: Vec<String>,
    /// 0-based position of the shown build. `None` when there is no compared build.
    pub active: Option<usize>,
    /// The shown build. `None` when there is no compared build.
    pub build: Option<BuildView>,
    /// What the shown build changes relative to the active build, without stats.
    pub diff: Option<BuildDiff>,
}

/// An edit of a compared build. The same edits of the active build have their own commands.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ComparedEdit {
    /// Selects the tree spec, item set, skill set, or config set.
    Sets {
        /// Tree spec and set selections to apply.
        selection: LoadoutSelection,
    },
    /// Converts the active tree spec to another tree version.
    ConvertTreeSpec {
        /// Target passive tree version.
        version: String,
        /// Whether to keep the unconverted tree spec.
        keep_original: bool,
    },
    /// Selects the 1-based main socket group.
    MainSocketGroup {
        /// One-based socket group index.
        group: u32,
    },
    /// Selects the 1-based active skill of a skill group.
    MainActiveSkill {
        /// Socket group index.
        group_index: usize,
        /// Selected skill within the group.
        active_skill: u32,
    },
    /// Changes the choices of the main skill.
    MainSkill {
        /// Skill calculation settings to update.
        choices: SkillChoicesUpdate,
    },
    /// Changes the choices of the Calcs view about a skill group.
    CalcsSkill {
        /// Socket group index.
        group_index: usize,
        /// Selected skill within the group. `None` keeps the current skill.
        active_skill: Option<u32>,
        /// Skill calculation settings to update.
        choices: SkillChoicesUpdate,
    },
    /// Sets a config input of the active config set.
    Config {
        /// Name of the option or entry.
        name: String,
        /// New configuration value.
        value: ConfigValue,
    },
    /// Removes a config input of the active config set.
    RemoveConfig {
        /// Name of the option or entry.
        name: String,
    },
    /// Sets the bandit and the pantheon gods. `None` keeps a choice.
    CharacterChoices {
        /// Bandit choice.
        bandit: Option<String>,
        /// Major Pantheon power.
        pantheon_major: Option<String>,
        /// Minor Pantheon power.
        pantheon_minor: Option<String>,
    },
    /// Toggles one passive node of the active tree spec.
    ToggleNode {
        /// Passive node ID.
        node_id: u32,
        /// Weapon set for the allocation.
        weapon_set: u32,
    },
    /// Allocates passive nodes of the active tree spec.
    AllocateNodes {
        /// Passive node IDs to allocate.
        node_ids: Vec<u32>,
        /// Weapon set for the allocation.
        weapon_set: u32,
    },
    /// Sets or clears the mastery effect of a passive node.
    SetMasteryEffect {
        /// Passive node ID.
        node_id: u32,
        /// ID of the effect to select. `None` clears the selected effect.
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
            ConfigValue::Bool { value } => state.set_config_bool(name, value),
            ConfigValue::Number { value } => state.set_config_number(name, value),
            ConfigValue::Text { value } => state.set_config_text(&name, &value),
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

impl Workbench {
    /// The compared builds, with the shown build calculated outside the state lock.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn compare_view(&self) -> Result<CompareView, WorkbenchError> {
        let (list, shown) = {
            let state = self.lock()?;
            let list = state.compared_build_list();
            let shown = match list.active {
                Some(index) => {
                    let primary = state
                        .active_build()
                        .cloned()
                        .ok_or(AppError::NoActiveBuild)?;
                    let compared = state.compared_build(index)?;
                    let doc = compared
                        .active_build()
                        .cloned()
                        .ok_or(AppError::NoActiveBuild)?;
                    let bundle = state
                        .bundle_shared(doc.game)
                        .ok_or(AppError::BundleNotLoaded(doc.game))?;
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
    ) -> Result<CompareView, WorkbenchError> {
        change(&mut *self.lock()?)?;
        self.compare_view()
    }

    /// Adds a comparison build from pasted XML or a share code.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn add_compared_build(
        &self,
        input: &str,
        label: &str,
    ) -> Result<CompareView, WorkbenchError> {
        let doc = import_build_input(input)?;
        self.compare_change(|state| state.add_compared_document(doc, label))
    }

    /// Adds a saved build to the comparison list.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn add_compared_saved_build(&self, name: &str) -> Result<CompareView, WorkbenchError> {
        let xml = self.builds.load(name)?;
        self.add_compared_build(&xml, saved_label(name))
    }

    /// Applies an edit to the comparison build at the given index.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn edit_compared_build(
        &self,
        index: usize,
        edit: ComparedEdit,
    ) -> Result<CompareView, WorkbenchError> {
        self.compare_change(|state| apply_edit(state.compared_build_mut(index)?, edit))
    }

    /// Calculates the compared build at `index` with the main skill of `target`.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn inspect_compared_calcs(
        &self,
        index: usize,
        target: &CalcsSkillTarget,
        cell: Option<&str>,
    ) -> Result<CalcsInspectView, WorkbenchError> {
        let state = self.lock()?;
        let compared = state.compared_build(index)?;
        let doc = compared.active_build().ok_or(AppError::NoActiveBuild)?;
        let bundle = compared
            .bundle(doc.game)
            .ok_or(AppError::BundleNotLoaded(doc.game))?;
        calcs_inspect_view(doc, bundle, target, cell)
    }

    /// The cells of the Calcs rows that show the same value for the active build and the
    /// compared build at `index` but whose modifiers or stat breakdowns differ.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn compare_calcs_differences(
        &self,
        index: usize,
        primary: &CalcsSkillTarget,
        compared: &CalcsSkillTarget,
    ) -> Result<Vec<String>, WorkbenchError> {
        let (own, other, bundle) = {
            let state = self.lock()?;
            let own = state
                .active_build()
                .cloned()
                .ok_or(AppError::NoActiveBuild)?;
            let session = state.compared_build(index)?;
            let other = session
                .active_build()
                .cloned()
                .ok_or(AppError::NoActiveBuild)?;
            let bundle = state
                .bundle_shared(own.game)
                .ok_or(AppError::BundleNotLoaded(own.game))?;
            (own, other, bundle)
        };
        let side = |doc, target| CalcsSide { doc, target };
        calcs_breakdown_differences(&bundle, side(&own, primary), side(&other, compared))
            .map(|cells| cells.into_iter().collect())
            .map_err(WorkbenchError::from)
    }

    /// Calculates the compare power report outside the state lock.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable, the calculation fails, or
    /// `cancel` is cancelled.
    pub fn compare_power_report(
        &self,
        index: usize,
        stat: &str,
        categories: ComparePowerCategories,
        cancel: &CancelToken,
    ) -> Result<ComparePowerReport, WorkbenchError> {
        let snapshot = self.lock()?.compare_power_snapshot(index)?;
        snapshot
            .compute(stat, categories, cancel)
            .map_err(WorkbenchError::from)
    }
}

#[cfg(test)]
mod tests;

impl Workbench {
    /// Removes a comparison build.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn remove_compared_build(&self, index: usize) -> Result<CompareView, WorkbenchError> {
        self.compare_change(|session| session.remove_compared_build(index))
    }

    /// Selects a comparison build for display.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn select_compared_build(&self, index: usize) -> Result<CompareView, WorkbenchError> {
        self.compare_change(|session| session.select_compared_build(index))
    }

    /// Calculates the stat changes from using an item from a comparison build.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn preview_compared_item(
        &self,
        index: usize,
        place: &ComparedItemPlace,
    ) -> Result<ItemDiffPreview, WorkbenchError> {
        self.lock()?
            .preview_compared_item(index, place)
            .map_err(WorkbenchError::from)
    }

    /// The gem states and the skill effects of skill group `group_index` of the compared build at
    /// `index`, for the support highlight of the Skills view.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn compared_group_gem_states(
        &self,
        index: usize,
        group_index: usize,
    ) -> Result<GroupGemStates, WorkbenchError> {
        self.lock()?
            .compared_build(index)
            .and_then(|compared| compared.skill_group_gem_states(group_index))
            .map_err(WorkbenchError::from)
    }

    /// Copies a tree spec from a comparison build.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn copy_compared_spec(
        &self,
        index: usize,
        activate: bool,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|session| session.copy_compared_spec(index, activate))
    }

    /// Copies an item from a comparison build, with the option to equip it.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn copy_compared_item(
        &self,
        index: usize,
        place: &ComparedItemPlace,
        equip: bool,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|session| session.copy_compared_item(index, place, equip))
    }

    /// Copies the active configuration set from a comparison build.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn copy_compared_config(&self, index: usize) -> Result<BuildView, WorkbenchError> {
        self.edit(|session| session.copy_compared_config(index))
    }
}
