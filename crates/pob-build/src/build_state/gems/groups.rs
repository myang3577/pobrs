//! Skill group reorder and paste edits that keep `main_socket_group` on the same logical group.

use pob_core::Game;
use pob_core::build_xml::{
    BuildDocument, GemSpec, SkillCount, SkillGroup, SkillSet, SkillWeaponSets, Unmodeled,
};
use pob_data_gen::game_data::GemListing;

use super::{GemCorruption, GemPick, MAX_FORM_LEVEL, MAX_SKILL_COUNT};
use crate::BuildError;
use crate::build_state::BuildState;
use crate::build_state::edit::{
    active_skill_set_mut, active_skill_set_ref, ensure_active_skill_set_mut, trim_non_empty,
};
use crate::build_state::items::active_item_set_ref;

/// A gem of a pasted skill group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GemPaste {
    /// Display name of the gem.
    pub name_spec: String,
    /// Upstream gem id, when the copy has it.
    pub gem_id: Option<String>,
    /// Id of the granted skill, when the copy has it.
    pub skill_id: Option<String>,
    /// Gem level, limited to `1..=40`.
    pub level: u32,
    /// Gem quality, limited to `0..=100`.
    pub quality: u32,
    /// Whether the gem is enabled.
    pub enabled: bool,
    /// Gem count, limited to `1..=999`. It can have a fraction.
    pub count: SkillCount,
    /// Corruption of the gem. Only `PoE` 2 gems have one.
    pub corruption: GemCorruption,
}

/// A copied skill group to paste into the active skill set in one edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillGroupPaste {
    /// User label. A blank label is removed.
    pub label: Option<String>,
    /// Item slot name. A blank slot is removed.
    pub slot: Option<String>,
    /// Whether the group is enabled.
    pub enabled: bool,
    /// Whether the group counts toward Full DPS.
    pub include_in_full_dps: bool,
    /// Weapon sets that the group uses. `PoE` 2 only.
    pub weapon_sets: SkillWeaponSets,
    /// Gems in order. Must not be empty.
    pub gems: Vec<GemPaste>,
}

/// The 1-based `main_socket_group` after the group at 0-based `from` moves to `to`. Upstream
/// `SkillListControl:OnOrderChange` with 1-based indexes.
pub(super) fn main_group_after_move(main: u32, from: usize, to: usize) -> u32 {
    let (Ok(from), Ok(to)) = (u32::try_from(from + 1), u32::try_from(to + 1)) else {
        return main;
    };
    if main == from {
        to
    } else if main > from && main <= to {
        main - 1
    } else if main < from && main >= to {
        main + 1
    } else {
        main
    }
}

/// The active skill set when it has a group at `index`.
fn set_with_group(doc: &mut BuildDocument, index: usize) -> Result<&mut SkillSet, BuildError> {
    active_skill_set_mut(doc)
        .filter(|set| index < set.groups.len())
        .ok_or_else(|| BuildError::NotFound(format!("skill group {index}")))
}

impl BuildState {
    /// Deletes every skill group of the active skill set, as upstream Delete All does. The groups
    /// that items or passives grant come back, because the build still has their sources.
    /// `main_socket_group` stays as upstream leaves it.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported.
    pub fn remove_all_skill_groups(&mut self) -> Result<(), BuildError> {
        self.recorded(|state| {
            if let Some(set) = active_skill_set_mut(state.active_build_mut()?) {
                set.groups.clear();
            }
            Ok(())
        })
    }

    /// Moves the skill group at `from_index` of the active skill set to `to_index`, its index
    /// after the move. `main_socket_group` and the group of the Calcs tab keep the same groups, as
    /// upstream does for a drag.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or an index is not a group of the set.
    pub fn move_skill_group(
        &mut self,
        from_index: usize,
        to_index: usize,
    ) -> Result<(), BuildError> {
        self.recorded(|state| {
            let doc = state.active_build_mut()?;
            let set = set_with_group(doc, from_index)?;
            if to_index >= set.groups.len() {
                return Err(BuildError::NotFound(format!("skill group {to_index}")));
            }
            let group = set.groups.remove(from_index);
            set.groups.insert(to_index, group);
            doc.meta.main_socket_group =
                main_group_after_move(doc.meta.main_socket_group, from_index, to_index);
            doc.calcs.skill_number =
                main_group_after_move(doc.calcs.skill_number, from_index, to_index);
            Ok(())
        })
    }

    /// Appends a copied skill group to the active skill set in one undoable edit and returns its
    /// index, like upstream `SkillsTab:PasteSocketGroup`. Gem ids resolve like
    /// [`Self::add_gem`].
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the paste has no gems, or a gem name is blank.
    pub fn paste_skill_group(&mut self, paste: SkillGroupPaste) -> Result<usize, BuildError> {
        if paste.gems.is_empty() {
            return Err(BuildError::InvalidInput(
                "a pasted skill group needs at least one gem".to_owned(),
            ));
        }
        self.recorded(|state| {
            let doc = state.active_build_ref()?;
            let game = doc.game;
            let mut gems = Vec::with_capacity(paste.gems.len());
            for (index, gem) in paste.gems.iter().enumerate() {
                let name = gem.name_spec.trim();
                if name.is_empty() {
                    return Err(BuildError::InvalidInput("gem name is empty".to_owned()));
                }
                let pick = GemPick {
                    name,
                    gem_id: gem.gem_id.as_deref(),
                    skill_id: gem.skill_id.as_deref(),
                };
                let (gem_id, skill_id) =
                    resolve_pasted_gem(state, doc, &pick, paste.weapon_sets, index);
                let mut spec = GemSpec {
                    name_spec: name.to_owned(),
                    skill_id,
                    gem_id,
                    level: Some(gem.level.clamp(1, MAX_FORM_LEVEL)),
                    quality: Some(gem.quality.min(100)),
                    enabled: gem.enabled,
                    count: gem
                        .count
                        .clamp(SkillCount::ONE, SkillCount::from(MAX_SKILL_COUNT)),
                    enable_global1: true,
                    enable_global2: true,
                    ..GemSpec::default()
                };
                if game == Game::Poe2 {
                    gem.corruption.apply_to(&mut spec);
                }
                gems.push(spec);
            }
            let set = ensure_active_skill_set_mut(state.active_build_mut()?);
            set.groups.push(SkillGroup {
                slot: trim_non_empty(paste.slot),
                enabled: paste.enabled,
                label: trim_non_empty(paste.label),
                source: None,
                imbued_support: None,
                main_active_skill: 1,
                main_active_skill_calcs: 1,
                include_in_full_dps: paste.include_in_full_dps,
                group_count: None,
                weapon_sets: paste.weapon_sets,
                gems,
                unmodeled: Unmodeled::default(),
            });
            Ok(set.groups.len() - 1)
        })
    }
}

fn resolve_pasted_gem(
    state: &BuildState,
    doc: &BuildDocument,
    pick: &GemPick<'_>,
    sets: SkillWeaponSets,
    index: usize,
) -> (Option<String>, Option<String>) {
    let resolved = state.resolve_gem(doc.game, pick);
    if doc.game != Game::Poe2 || index != 0 || pick.gem_id.is_some() || pick.skill_id.is_some() {
        return resolved.unzip();
    }
    let listed = resolved.as_ref().is_some_and(|(gem_id, _)| {
        state
            .game_data(doc.game)
            .and_then(|game_data| game_data.data.gem_by_id(gem_id))
            .is_some_and(|gem| gem.listing != GemListing::Hidden)
    });
    if listed {
        resolved.unzip()
    } else {
        (
            None,
            pasted_default_skill(doc, sets, pick.name).map(str::to_owned),
        )
    }
}

fn pasted_default_skill<'a>(
    doc: &'a BuildDocument,
    sets: SkillWeaponSets,
    name: &str,
) -> Option<&'a str> {
    let active = active_item_set_ref(doc).map_or(1, |set| set.weapon_set);
    let weapon_set = sets.active_set(active);
    let mut skills = active_skill_set_ref(doc)?
        .groups
        .iter()
        .filter_map(|group| {
            if group.source.as_deref() != Some("Default Attack")
                || pob_poe2::calc::weapon_slot_set(group.slot.as_deref()?) != Some(weapon_set)
            {
                return None;
            }
            let gem = group.gems.first()?;
            (gem.name_spec == name)
                .then_some(gem.skill_id.as_deref())
                .flatten()
        });
    let skill = skills.next()?;
    skills.next().is_none().then_some(skill)
}
