//! Edits of the choices of a skill: its part, stages, mines, stat set, and minion.

mod group;
#[cfg(test)]
mod tests;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup};
use pob_data_gen::game_data::{GameDataBundle, SkillDef};
use serde::Deserialize;

pub(crate) use self::group::ChoiceGroup;
use self::group::choice_gem;
use super::edits::{PatchField, validate_count};
use crate::state::AppState;
use crate::state::edit::{active_skill_set_mut, active_skill_set_ref, not_found, skill_group_mut};
use crate::{AppError, GameBundle};

/// Choices of an active skill to change. A field that is absent keeps its value.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct SkillChoicesUpdate {
    /// 1-based part of the skill.
    pub skill_part: Option<u32>,
    /// Number of stages (`0..=999`).
    #[serde(default)]
    pub stages: PatchField<u32>,
    /// Number of active mines (`0..=999`).
    #[serde(default)]
    pub mines: PatchField<u32>,
    /// 1-based stat set of the skill (`PoE` 2).
    pub stat_set: Option<u32>,
    /// Minion type ID of the minion that the skill summons.
    pub minion: Option<String>,
    /// ID of the item set that the minion wears.
    pub minion_item_set: Option<u32>,
    /// 1-based skill of the minion.
    pub minion_skill: Option<u32>,
    /// 1-based stat set of the skill of the minion (`PoE` 2).
    pub minion_stat_set: Option<u32>,
}

fn invalid(message: String) -> AppError {
    AppError::InvalidInput(message)
}

/// Returns an error when `value` is not in `1..=max`.
fn check_choice(what: &str, value: u32, max: usize) -> Result<u32, AppError> {
    let max = u32::try_from(max).unwrap_or(u32::MAX).max(1);
    if !(1..=max).contains(&value) {
        return Err(invalid(format!("{what} {value} is not in 1..={max}")));
    }
    Ok(value)
}

/// Index of the main skill group of `doc`. A build without that group uses the last one, as the
/// calculation does.
pub(crate) fn main_group_index(doc: &BuildDocument) -> usize {
    let count = active_skill_set_ref(doc).map_or(0, |set| set.groups.len());
    let position = usize::try_from(doc.meta.main_socket_group).unwrap_or(usize::MAX);
    let position = match doc.game {
        Game::Poe1 => position.max(1),
        Game::Poe2 => position,
    };
    position.min(count).checked_sub(1).unwrap_or(usize::MAX)
}

/// The output that a choice is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChoiceTab {
    /// The main output of the build.
    Main,
    /// The Calcs tab, which has its own choices.
    Calcs,
}

/// Exchanges the choices of the main output and of the Calcs tab in the groups that have the
/// choices about the group at `group_index`.
pub(crate) fn swap_calcs_choices(
    doc: &mut BuildDocument,
    group_index: usize,
    choices: &ChoiceGroup,
) {
    let groups = active_skill_set_mut(doc).map_or(&mut [][..], |set| set.groups.as_mut_slice());
    for (index, group) in groups.iter_mut().enumerate() {
        if index == group_index || index == choices.index {
            group.swap_calcs_choices();
        }
    }
}

/// The choices of the group at `group_index`.
pub(crate) fn find_choice_group(
    doc: &BuildDocument,
    data: &GameDataBundle,
    group_index: usize,
) -> Result<ChoiceGroup, AppError> {
    ChoiceGroup::find(doc, data, group_index).ok_or_else(|| {
        let count = active_skill_set_ref(doc).map_or(0, |set| set.groups.len());
        invalid(format!("skill group {group_index} is not in 0..{count}"))
    })
}

/// Makes `active_skill` the active skill of a group in the output `tab`, if it is given, and
/// changes the choices of the active skill.
fn update_skill_choices(
    doc: &mut BuildDocument,
    bundle: &GameBundle,
    (group_index, tab): (usize, ChoiceTab),
    active_skill: Option<u32>,
    update: &SkillChoicesUpdate,
) -> Result<(), AppError> {
    if let Some(id) = update.minion_item_set
        && !doc.item_sets.iter().any(|set| set.id == id)
    {
        return Err(AppError::NotFound(format!("item set {id}")));
    }
    let choices = find_choice_group(doc, &bundle.data, group_index)?;
    let swap = |doc: &mut BuildDocument| {
        if tab == ChoiceTab::Calcs {
            swap_calcs_choices(doc, group_index, &choices);
        }
    };
    swap(doc);
    if let Some(active) = active_skill {
        skill_group_mut(doc, choices.index)?.main_active_skill = selected_skill(&choices, active)?;
    }
    if *update != SkillChoicesUpdate::default() {
        let selected = skill_group_mut(doc, choices.index)?.main_active_skill;
        let (option, (group, gem)) = choices
            .skill(selected)
            .ok_or_else(|| invalid("the skill group has no active skill".to_owned()))?;
        let skill = option
            .skill_id
            .as_deref()
            .and_then(|id| bundle.data.skill_by_id(id))
            .ok_or_else(|| AppError::NotFound(format!("skill '{}'", option.name)))?;
        let gem = &mut skill_group_mut(doc, group)?.gems[gem];
        update.apply_to(gem, skill, &bundle.data)?;
    }
    swap(doc);
    Ok(())
}

/// The position that selects the active skill `active` of a group.
fn selected_skill(choices: &ChoiceGroup, active: u32) -> Result<u32, AppError> {
    let count = choices.skill_count();
    let is_valid = usize::try_from(active).is_ok_and(|active| (1..=count).contains(&active));
    if !is_valid {
        return Err(invalid(format!(
            "active skill {active} is not in 1..={count}"
        )));
    }
    choices
        .select(active)
        .ok_or_else(|| invalid("the group that uses the skill has it turned off".to_owned()))
}

/// The active skills that the group at `group_index` selects in the main output and in the Calcs
/// tab, as 1-based positions.
#[must_use]
pub fn group_selected_skills(
    doc: &BuildDocument,
    data: Option<&GameDataBundle>,
    group_index: usize,
) -> [u32; 2] {
    let Some(groups) = active_skill_set_ref(doc).map(|set| &set.groups) else {
        return [1, 1];
    };
    let saved = |index: usize| {
        let selected =
            |group: &SkillGroup| [group.main_active_skill, group.main_active_skill_calcs];
        groups.get(index).map_or([1, 1], selected)
    };
    match data.and_then(|data| ChoiceGroup::find(doc, data, group_index)) {
        Some(choices) if choices.index != group_index => {
            saved(choices.index).map(|selected| choices.selected(selected).unwrap_or(1))
        }
        _ => saved(group_index),
    }
}

impl SkillChoicesUpdate {
    /// Changes the choices of the skill `skill` that `gem` grants.
    fn apply_to(
        &self,
        gem: &mut GemSpec,
        skill: &SkillDef,
        data: &GameDataBundle,
    ) -> Result<(), AppError> {
        if let Some(part) = self.skill_part {
            gem.skill_part = Some(check_choice("skill part", part, skill.parts.len())?);
        }
        for (what, count) in [("stage", self.stages), ("mine", self.mines)] {
            if let PatchField::Set(count) = count {
                validate_count(&format!("{what} count"), count)?;
            }
        }
        self.stages.apply_to(&mut gem.skill_stage_count);
        self.mines.apply_to(&mut gem.skill_mine_count);
        if let Some(set) = self.stat_set {
            let set = check_choice("stat set", set, skill.stat_sets.len())?;
            gem.stat_set_indexes.insert(skill.id.clone(), set);
        }
        if let Some(id) = &self.minion {
            if !data.minions.contains_key(id) {
                return Err(AppError::NotFound(format!("minion '{id}'")));
            }
            gem.minion.minion = Some(id.clone());
        }
        if let Some(id) = self.minion_item_set {
            gem.skill_minion_item_set = Some(id);
        }
        if let Some(number) = self.minion_skill {
            gem.minion.skill = Some(check_choice("minion skill", number, usize::MAX)?);
        }
        if let Some(set) = self.minion_stat_set {
            let set = check_choice("minion stat set", set, usize::MAX)?;
            let minion_skill = gem.minion.skill.unwrap_or(1);
            let sets = gem.minion.stat_sets.entry(skill.id.clone()).or_default();
            sets.insert(minion_skill, set);
        }
        Ok(())
    }
}

impl AppState {
    /// The gem that has the choices about the gem at `gem_index` of a skill group.
    pub(super) fn choice_gem_mut(
        &mut self,
        group_index: usize,
        gem_index: usize,
    ) -> Result<&mut GemSpec, AppError> {
        let doc = self.active_build_ref()?;
        let gem = (group_index, gem_index);
        let (group_index, gem_index) = self
            .bundle(doc.game)
            .map_or(gem, |bundle| choice_gem(doc, &bundle.data, gem));
        skill_group_mut(self.active_build_mut()?, group_index)?
            .gems
            .get_mut(gem_index)
            .ok_or_else(|| not_found(format_args!("gem {gem_index}")))
    }

    /// Makes `active` the main active skill of a skill group. The calculation limits it to the
    /// active skills of the group.
    pub(super) fn select_active_skill(
        &mut self,
        group_index: usize,
        active: u32,
    ) -> Result<(), AppError> {
        let doc = self.active_build_ref()?;
        let choices = self
            .bundle(doc.game)
            .and_then(|bundle| ChoiceGroup::find(doc, &bundle.data, group_index))
            .filter(|choices| choices.index != group_index);
        let (index, position) = match choices {
            Some(choices) => (choices.index, selected_skill(&choices, active)?),
            None => (group_index, active),
        };
        skill_group_mut(self.active_build_mut()?, index)?.main_active_skill = position;
        Ok(())
    }

    /// Changes the choices of the main skill of the active build.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, the build has no
    /// main skill, or a choice does not exist.
    pub fn update_main_skill_choices(
        &mut self,
        update: &SkillChoicesUpdate,
    ) -> Result<(), AppError> {
        self.recorded(|state| {
            let bundle = state.active_bundle()?;
            let doc = state.active_build_mut()?;
            let group_index = main_group_index(doc);
            update_skill_choices(doc, &bundle, (group_index, ChoiceTab::Main), None, update)
        })
    }

    /// Changes the active skill of a skill group in the Calcs tab, and the choices of that skill.
    /// The main output keeps its choices.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, or the group, the
    /// active skill, or a choice does not exist.
    pub fn update_calcs_skill_choices(
        &mut self,
        group_index: usize,
        active_skill: Option<u32>,
        update: &SkillChoicesUpdate,
    ) -> Result<(), AppError> {
        self.recorded(|state| {
            let bundle = state.active_bundle()?;
            let doc = state.active_build_mut()?;
            let target = (group_index, ChoiceTab::Calcs);
            update_skill_choices(doc, &bundle, target, active_skill, update)
        })
    }
}
