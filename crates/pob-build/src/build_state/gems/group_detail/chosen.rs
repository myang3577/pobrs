//! The gem that a gem slot of the Skills tab holds after the user chooses a gem in the slot's gem
//! combobox (`SkillsTab.lua` gem `nameSpec`, `GemSelectControl:CalcOutputWithThisGem`). The slot
//! after the last gem adds a gem. The other slots replace their gem.

use pob_core::build_xml::{BuildDocument, GemSpec, SkillCount, SkillGroup};
use pob_data_gen::game_data::{GameDataBundle, GemDef};

use super::super::{GemPick, new_gem_defaults, picked_gem};
use crate::BuildError;
use crate::build_state::BuildState;
use crate::build_state::edit::{not_found, skill_group_mut};

/// The gem `def` in a slot that holds `current`. A new gem takes the defaults of the Gem
/// Options. A replaced gem keeps its quality, count, and states, and takes the default level of
/// `def` (`SkillsTab:ProcessGemLevel`).
pub(crate) fn chosen_gem_spec(
    doc: &BuildDocument,
    data: &GameDataBundle,
    def: &GemDef,
    current: Option<&GemSpec>,
) -> GemSpec {
    let defaults = new_gem_defaults(doc, data, def);
    let mut spec = current.cloned().unwrap_or_else(|| {
        let mut gem = GemSpec {
            enabled: true,
            count: SkillCount::ONE,
            enable_global1: true,
            enable_global2: true,
            ..GemSpec::default()
        };
        defaults.apply(&mut gem);
        gem
    });
    def.name.clone_into(&mut spec.name_spec);
    spec.gem_id = Some(def.id.clone());
    spec.skill_id = Some(def.granted_effect_id.clone());
    spec.level = Some(defaults.level);
    spec
}

/// Puts `gem` in slot `gem_index` of `group`: it replaces the gem of the slot, or follows the last
/// gem when `gem_index` is the gem count. Returns the replaced gem.
///
/// # Errors
///
/// Returns an error if `gem_index` is past the slot after the last gem.
pub(crate) fn place_gem(
    group: &mut SkillGroup,
    gem_index: usize,
    gem: GemSpec,
) -> Result<Option<GemSpec>, BuildError> {
    if gem_index == group.gems.len() {
        group.gems.push(gem);
        return Ok(None);
    }
    let slot = group
        .gems
        .get_mut(gem_index)
        .ok_or_else(|| not_found(format_args!("gem slot {gem_index}")))?;
    Ok(Some(std::mem::replace(slot, gem)))
}

/// Undoes [`place_gem`]: puts `replaced` back, or removes the added gem.
pub(crate) fn unplace_gem(group: &mut SkillGroup, gem_index: usize, replaced: Option<GemSpec>) {
    match replaced {
        Some(gem) => {
            if let Some(slot) = group.gems.get_mut(gem_index) {
                *slot = gem;
            }
        }
        None => {
            group.gems.pop();
        }
    }
}

impl BuildState {
    /// The gem `pick` in slot `gem_index` of a group of the active skill set, as
    /// [`BuildState::replace_gem`] and [`BuildState::add_gem`] set it.
    /// Returns `None` when the game data does not know the gem.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the group does not exist.
    pub(in crate::build_state) fn chosen_gem(
        &self,
        group_index: usize,
        gem_index: usize,
        pick: &GemPick<'_>,
    ) -> Result<Option<GemSpec>, BuildError> {
        let (doc, group) = self.group_ref(group_index)?;
        let Some(data) = self.game_data(doc.game).map(|game_data| &game_data.data) else {
            return Ok(None);
        };
        Ok(picked_gem(data, pick)
            .map(|def| chosen_gem_spec(doc, data, def, group.gems.get(gem_index))))
    }

    /// The level that gem `gem_id` takes when the user chooses it in a gem slot
    /// (`SkillsTab:ProcessGemLevel`), for the gem tooltip of the gem combobox list.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the game data is not loaded, or the gem is
    /// unknown.
    pub fn chosen_gem_level(&self, gem_id: &str) -> Result<u32, BuildError> {
        let doc = self.active_build_ref()?;
        let data = &self
            .game_data(doc.game)
            .ok_or(BuildError::GameDataNotLoaded(doc.game))?
            .data;
        let def = data
            .gem_by_id(gem_id)
            .ok_or_else(|| BuildError::InvalidInput(format!("unknown gem {gem_id}")))?;
        Ok(new_gem_defaults(doc, data, def).level)
    }

    /// Replaces gem `gem_index` of a skill group of the active skill set with the gem `pick`,
    /// which resolves by `pick.gem_id`, then `pick.skill_id`, then `pick.name`.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the gem is unknown, the group or the gem does
    /// not exist, or an item or a passive grants the gem.
    pub fn replace_gem(
        &mut self,
        group_index: usize,
        gem_index: usize,
        pick: &GemPick<'_>,
    ) -> Result<(), BuildError> {
        self.recorded(|state| {
            let group = skill_group_mut(state.active_build_mut()?, group_index)?;
            if gem_index >= group.gems.len() {
                return Err(not_found(format_args!(
                    "gem {gem_index} of skill group {group_index}"
                )));
            }
            state.check_gem_editable(group_index, gem_index)?;
            let gem = state
                .chosen_gem(group_index, gem_index, pick)?
                .ok_or_else(|| BuildError::InvalidInput(format!("unknown gem {}", pick.name)))?;
            let group = skill_group_mut(state.active_build_mut()?, group_index)?;
            place_gem(group, gem_index, gem).map(drop)
        })
    }
}
