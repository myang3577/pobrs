//! Skill group reorder, duplicate, and paste edits that keep `main_socket_group` on the same
//! logical group.

use pob_core::Game;
use pob_core::build_xml::{
    BuildDocument, GemSpec, SkillGroup, SkillSet, SkillWeaponSets, Unmodelled,
};
use serde::{Deserialize, Serialize};

use super::{GemCorruption, GemPick, MAX_FORM_LEVEL, MAX_SKILL_COUNT};
use crate::AppError;
use crate::state::AppState;
use crate::state::edit::{active_skill_set_mut, ensure_active_skill_set_mut, trim_non_empty};

/// A gem of a pasted skill group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GemPaste {
    /// Display name of the gem.
    pub name_spec: String,
    /// Upstream gem id, when the copy has it.
    #[serde(default)]
    pub gem_id: Option<String>,
    /// Id of the granted skill, when the copy has it.
    #[serde(default)]
    pub skill_id: Option<String>,
    /// Gem level, limited to `1..=40`.
    pub level: u32,
    /// Gem quality, limited to `0..=100`.
    pub quality: u32,
    /// Whether the gem is enabled.
    pub enabled: bool,
    /// Gem count, limited to `1..=999`.
    pub count: u32,
    /// Corruption of the gem. Only `PoE` 2 gems have one.
    pub corruption: GemCorruption,
}

/// A copied skill group to paste into the active skill set in one edit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillGroupPaste {
    /// User label. A blank label is removed.
    #[serde(default)]
    pub label: Option<String>,
    /// Item slot name. A blank slot is removed.
    #[serde(default)]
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
fn set_with_group(doc: &mut BuildDocument, index: usize) -> Result<&mut SkillSet, AppError> {
    active_skill_set_mut(doc)
        .filter(|set| index < set.groups.len())
        .ok_or_else(|| AppError::NotFound(format!("skill group {index}")))
}

/// Shifts `main_socket_group` and the group of the Calcs tab up by one when a group is inserted
/// at 0-based `index` before them, so that they keep their groups.
fn shift_main_group_for_insert(doc: &mut BuildDocument, index: usize) {
    for group in [&mut doc.meta.main_socket_group, &mut doc.calcs.skill_number] {
        if usize::try_from(*group).is_ok_and(|number| number > index) {
            *group = group.saturating_add(1);
        }
    }
}

impl AppState {
    /// Deletes every skill group of the active skill set, as upstream Delete All does. The groups
    /// that items or passives grant come back, because the build still has their sources.
    /// `main_socket_group` stays as upstream leaves it.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported.
    pub fn remove_all_skill_groups(&mut self) -> Result<(), AppError> {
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
    pub fn move_skill_group(&mut self, from_index: usize, to_index: usize) -> Result<(), AppError> {
        self.recorded(|state| {
            let doc = state.active_build_mut()?;
            let set = set_with_group(doc, from_index)?;
            if to_index >= set.groups.len() {
                return Err(AppError::NotFound(format!("skill group {to_index}")));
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

    /// Inserts a copy of the skill group at `group_index` right after it and returns the index of
    /// the copy. The copy is a user group: it has no item source and no imbued support, because
    /// a slot holds at most one imbued support. `main_socket_group` keeps the same group.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the group does not exist.
    pub fn duplicate_skill_group(&mut self, group_index: usize) -> Result<usize, AppError> {
        self.recorded(|state| {
            let doc = state.active_build_mut()?;
            let set = set_with_group(doc, group_index)?;
            let copy = SkillGroup {
                source: None,
                imbued_support: None,
                ..set.groups[group_index].clone()
            };
            let copy_index = group_index + 1;
            set.groups.insert(copy_index, copy);
            shift_main_group_for_insert(doc, copy_index);
            Ok(copy_index)
        })
    }

    /// Appends a copied skill group to the active skill set in one undoable edit and returns its
    /// index, like upstream `SkillsTab:PasteSocketGroup`. Gem ids resolve like
    /// [`Self::add_gem`].
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the paste has no gems, or a gem name is blank.
    pub fn paste_skill_group(&mut self, paste: SkillGroupPaste) -> Result<usize, AppError> {
        if paste.gems.is_empty() {
            return Err(AppError::InvalidInput(
                "a pasted skill group needs at least one gem".to_owned(),
            ));
        }
        self.recorded(|state| {
            let game = state.active_build_ref()?.game;
            let mut gems = Vec::with_capacity(paste.gems.len());
            for gem in &paste.gems {
                let name = gem.name_spec.trim();
                if name.is_empty() {
                    return Err(AppError::InvalidInput("gem name is empty".to_owned()));
                }
                let pick = GemPick {
                    name,
                    gem_id: gem.gem_id.as_deref(),
                    skill_id: gem.skill_id.as_deref(),
                };
                let (gem_id, skill_id) = state.resolve_gem(game, &pick).unzip();
                let mut spec = GemSpec {
                    name_spec: name.to_owned(),
                    skill_id,
                    gem_id,
                    level: Some(gem.level.clamp(1, MAX_FORM_LEVEL)),
                    quality: Some(gem.quality.min(100)),
                    enabled: gem.enabled,
                    count: gem.count.clamp(1, MAX_SKILL_COUNT),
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
                unmodelled: Unmodelled::default(),
            });
            Ok(set.groups.len() - 1)
        })
    }
}
