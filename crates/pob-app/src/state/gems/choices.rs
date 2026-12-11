//! Edits of the choices of a skill: its part, stages, mines, stat set, and minion.

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, GemSpec};
use pob_data_gen::game_data::{GameDataBundle, SkillDef};
use serde::Deserialize;

use super::edits::{PatchField, validate_count};
use super::{ActiveSkillOption, group_active_skill_options};
use crate::state::AppState;
use crate::state::edit::{active_skill_set_mut, active_skill_set_ref};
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

/// Index in `options` of the active skill `active`, or of the main active skill of the group.
fn active_index(
    options: &[ActiveSkillOption],
    active: Option<u32>,
    main: u32,
) -> Result<Option<usize>, AppError> {
    let count = options.len();
    let Some(active) = active else {
        let main = usize::try_from(main).unwrap_or(1);
        return Ok((count > 0).then(|| main.clamp(1, count) - 1));
    };
    usize::try_from(active)
        .ok()
        .and_then(|active| active.checked_sub(1))
        .filter(|index| *index < count)
        .map(Some)
        .ok_or_else(|| invalid(format!("active skill {active} is not in 1..={count}")))
}

/// Makes `active_skill` the main active skill of a group, if it is given, and changes the choices
/// of the main active skill.
pub(crate) fn update_skill_choices(
    doc: &mut BuildDocument,
    bundle: &GameBundle,
    group_index: usize,
    active_skill: Option<u32>,
    update: &SkillChoicesUpdate,
) -> Result<(), AppError> {
    if let Some(id) = update.minion_item_set
        && !doc.item_sets.iter().any(|set| set.id == id)
    {
        return Err(AppError::NotFound(format!("item set {id}")));
    }
    let game = doc.game;
    let groups = active_skill_set_mut(doc).map_or(&mut [][..], |set| set.groups.as_mut_slice());
    let group_count = groups.len();
    let group = groups.get_mut(group_index).ok_or_else(|| {
        invalid(format!(
            "skill group {group_index} is not in 0..{group_count}"
        ))
    })?;
    let options = group_active_skill_options(game, Some(&bundle.data), group);
    let index = active_index(&options, active_skill, group.main_active_skill)?;
    if let Some(active) = active_skill {
        group.main_active_skill = active;
    }
    if *update == SkillChoicesUpdate::default() {
        return Ok(());
    }
    let option = index.map(|index| &options[index]);
    let option = option.ok_or_else(|| invalid("the skill group has no active skill".to_owned()))?;
    let skill = option
        .skill_id
        .as_deref()
        .and_then(|id| bundle.data.skill_by_id(id))
        .ok_or_else(|| AppError::NotFound(format!("skill '{}'", option.name)))?;
    let gem = &mut group.gems[option.gem_index];
    update.apply_to(gem, skill, &bundle.data)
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
            update_skill_choices(doc, &bundle, group_index, None, update)
        })
    }
}
