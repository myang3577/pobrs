//! Edits of the choices of a skill: its part, stages, mines, stat set, and minion.

mod group;
#[cfg(test)]
mod tests;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, GemSpec};
use pob_data_gen::game_data::{GameDataBundle, SkillDef};

pub(crate) use self::group::ChoiceGroup;
use super::edits::{PatchField, validate_count};
use crate::build_state::BuildState;
use crate::build_state::edit::{
    active_skill_set_mut, active_skill_set_ref, not_found, skill_group_mut,
};
use crate::{BuildError, GameData};

/// Choices of an active skill to change. A field that is absent keeps its value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SkillChoicesUpdate {
    /// 1-based part of the skill.
    pub skill_part: Option<u32>,
    /// Number of stages (`0..=999`).
    pub stages: PatchField<u32>,
    /// Number of active mines (`0..=999`).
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

fn invalid(message: String) -> BuildError {
    BuildError::InvalidInput(message)
}

/// Returns an error when `value` is not in `1..=max`.
fn check_choice(what: &str, value: u32, max: usize) -> Result<u32, BuildError> {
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

/// Exchanges the choices of the main output and of the Calcs tab of the group at `group_index`.
fn swap_calcs_choices(doc: &mut BuildDocument, group_index: usize) {
    if let Some(group) = active_skill_set_mut(doc).and_then(|set| set.groups.get_mut(group_index)) {
        group.swap_calcs_choices();
    }
}

/// The choices of the group at `group_index`.
pub(crate) fn find_choice_group(
    doc: &BuildDocument,
    data: &GameDataBundle,
    group_index: usize,
) -> Result<ChoiceGroup, BuildError> {
    ChoiceGroup::find(doc, data, group_index).ok_or_else(|| {
        let count = active_skill_set_ref(doc).map_or(0, |set| set.groups.len());
        invalid(format!("skill group {group_index} is not in 0..{count}"))
    })
}

/// Makes `active_skill` the active skill of a group in the output `tab`, if it is given, and
/// changes the choices of the active skill.
fn update_skill_choices(
    doc: &mut BuildDocument,
    game_data: &GameData,
    (group_index, tab): (usize, ChoiceTab),
    active_skill: Option<u32>,
    update: &SkillChoicesUpdate,
) -> Result<(), BuildError> {
    if let Some(id) = update.minion_item_set
        && !doc.item_sets.iter().any(|set| set.id == id)
    {
        return Err(BuildError::NotFound(format!("item set {id}")));
    }
    let choices = find_choice_group(doc, &game_data.data, group_index)?;
    let swap = |doc: &mut BuildDocument| {
        if tab == ChoiceTab::Calcs {
            swap_calcs_choices(doc, group_index);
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
            .and_then(|id| game_data.data.skill_by_id(id))
            .ok_or_else(|| BuildError::NotFound(format!("skill '{}'", option.name)))?;
        let item_set_label = update.minion_item_set.and_then(|id| {
            doc.item_sets.iter().find(|set| set.id == id).map(|set| {
                set.title
                    .clone()
                    .unwrap_or_else(|| "Default Item Set".to_owned())
            })
        });
        let game = doc.game;
        let gem = &mut skill_group_mut(doc, group)?.gems[gem];
        update.apply_to(gem, skill, &game_data.data)?;
        if game == Game::Poe2 {
            sync_poe2_minion(gem, update, &game_data.data, item_set_label.as_deref());
        }
    }
    swap(doc);
    Ok(())
}

/// Synchronizes `PoE` 2 minion / item-set selection between Main and Calcs fields and updates
/// `Spectre:` / `Companion:` gem names (`PoE 2 Build.lua:421-440`, `CalcsTab.lua:110-133`).
///
/// For `ChoiceTab::Calcs`, the group's Calcs and Main choices are swapped before this call, so
/// `gem.calcs` holds the Main fields that will be swapped back afterward; for `ChoiceTab::Main`,
/// `gem.calcs` holds the Calcs fields directly.
fn sync_poe2_minion(
    gem: &mut GemSpec,
    update: &SkillChoicesUpdate,
    data: &GameDataBundle,
    item_set_label: Option<&str>,
) {
    let mut label = None;
    if let Some(id) = update.minion_item_set {
        gem.calcs.skill_minion_item_set = Some(id);
        label = item_set_label.map(str::to_owned);
    }
    if let Some(id) = &update.minion {
        gem.calcs.minion.minion = Some(id.clone());
        label = data.minions.get(id).map(|m| m.name.clone());
    }
    if let Some(label) = label {
        if gem.name_spec.starts_with("Spectre:") {
            gem.name_spec = format!("Spectre: {label}");
        } else if gem.name_spec.starts_with("Companion:") {
            gem.name_spec = format!("Companion: {label}");
        }
    }
}

/// The position that selects the active skill `active` of a group.
fn selected_skill(choices: &ChoiceGroup, active: u32) -> Result<u32, BuildError> {
    let count = choices.skill_count();
    let is_valid = usize::try_from(active).is_ok_and(|active| (1..=count).contains(&active));
    if !is_valid {
        return Err(invalid(format!(
            "active skill {active} is not in 1..={count}"
        )));
    }
    Ok(active)
}

impl SkillChoicesUpdate {
    /// Changes the choices of the skill `skill` that `gem` grants.
    fn apply_to(
        &self,
        gem: &mut GemSpec,
        skill: &SkillDef,
        data: &GameDataBundle,
    ) -> Result<(), BuildError> {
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
                return Err(BuildError::NotFound(format!("minion '{id}'")));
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

impl BuildState {
    /// The gem at `gem_index` of a skill group, which has the choices about its skills.
    pub(super) fn choice_gem_mut(
        &mut self,
        group_index: usize,
        gem_index: usize,
    ) -> Result<&mut GemSpec, BuildError> {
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
    ) -> Result<(), BuildError> {
        skill_group_mut(self.active_build_mut()?, group_index)?.main_active_skill = active;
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
    ) -> Result<(), BuildError> {
        self.recorded(|state| {
            let game_data = state.active_game_data()?;
            let doc = state.active_build_mut()?;
            let group_index = main_group_index(doc);
            update_skill_choices(
                doc,
                &game_data,
                (group_index, ChoiceTab::Main),
                None,
                update,
            )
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
    ) -> Result<(), BuildError> {
        self.recorded(|state| {
            let game_data = state.active_game_data()?;
            let doc = state.active_build_mut()?;
            let target = (group_index, ChoiceTab::Calcs);
            update_skill_choices(doc, &game_data, target, active_skill, update)
        })
    }
}
