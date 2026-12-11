//! Edits for gem and skill group calculation controls.

use pob_core::Game;
use pob_core::build_xml::{GemSpec, SkillGroup, SkillWeaponSets};
use serde::{Deserialize, Serialize};

use super::super::AppState;
use super::super::edit::{active_skill_set_ref, not_found, skill_group_mut, trim_non_empty};
use crate::AppError;

/// Highest gem level that gem edits accept.
const MAX_GEM_LEVEL: u32 = 40;
/// Highest gem quality that gem edits accept.
const MAX_GEM_QUALITY: u32 = 100;
/// Highest gem, mine, stage, or group skill count that edits accept.
const MAX_SKILL_COUNT: u32 = 999;

/// Patch value for an optional field: omitted leaves it unchanged, `Clear` resets it to `None`,
/// and `Set(value)` replaces it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PatchField<T> {
    /// Leave the field unchanged (JSON key omitted).
    #[default]
    Keep,
    /// Clear the field to `None` (JSON `null`).
    Clear,
    /// Set the field to the provided value.
    Set(T),
}

impl<T> PatchField<T> {
    /// Returns whether this patch leaves the field unchanged.
    #[must_use]
    pub const fn is_keep(&self) -> bool {
        matches!(self, Self::Keep)
    }

    pub(super) fn apply_to(self, target: &mut Option<T>) {
        match self {
            Self::Keep => {}
            Self::Clear => *target = None,
            Self::Set(value) => *target = Some(value),
        }
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for PatchField<T> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        match Option::<T>::deserialize(deserializer)? {
            Some(value) => Ok(Self::Set(value)),
            None => Ok(Self::Clear),
        }
    }
}

pub(super) fn validate_count(label: &str, value: u32) -> Result<(), AppError> {
    if value > MAX_SKILL_COUNT {
        return Err(AppError::InvalidInput(format!(
            "{label} {value} is not in 0..={MAX_SKILL_COUNT}"
        )));
    }
    Ok(())
}

/// Fields to update on a gem. `None` / [`PatchField::Keep`] leaves a field unchanged.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GemUpdate {
    /// New gem level (`1..=40`).
    pub level: Option<u32>,
    /// New gem quality (`0..=100`).
    pub quality: Option<u32>,
    /// New gem count (`0..=999`).
    pub count: Option<u32>,
    /// Active mine count (`0..=999`). [`PatchField::Clear`] clears it.
    #[serde(default)]
    pub skill_mine_count: PatchField<u32>,
    /// Active stage count (`0..=999`). [`PatchField::Clear`] clears it.
    #[serde(default)]
    pub skill_stage_count: PatchField<u32>,
    /// Whether the first skill of the gem is enabled, if it has a global effect.
    pub enable_global1: Option<bool>,
    /// Whether the second skill of the gem is enabled, if it has a global effect.
    pub enable_global2: Option<bool>,
    /// Corruption of the gem (`PoE` 2).
    pub corruption: Option<GemCorruption>,
}

/// Corruption of a gem (`PoE` 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GemCorruption {
    /// The gem is not corrupted.
    None,
    /// The gem is corrupted.
    Corrupted,
    /// The corruption added a level.
    LevelUp,
    /// The corruption removed a level.
    LevelDown,
}

impl GemCorruption {
    /// The corruption of `gem`.
    #[must_use]
    pub const fn of(gem: &GemSpec) -> Self {
        match gem.corrupt_level {
            1 => Self::LevelUp,
            -1 => Self::LevelDown,
            _ if gem.corrupted => Self::Corrupted,
            _ => Self::None,
        }
    }

    pub(super) fn apply_to(self, gem: &mut GemSpec) {
        gem.corrupted = self != Self::None;
        gem.corrupt_level = match self {
            Self::None | Self::Corrupted => 0,
            Self::LevelUp => 1,
            Self::LevelDown => -1,
        };
    }
}

impl GemUpdate {
    fn is_empty(&self) -> bool {
        self.level.is_none()
            && self.quality.is_none()
            && self.count.is_none()
            && self.skill_mine_count.is_keep()
            && self.skill_stage_count.is_keep()
            && self.enable_global1.is_none()
            && self.enable_global2.is_none()
            && self.corruption.is_none()
    }

    /// Whether the update changes the gem, and not only how the build uses its skill.
    fn changes_gem(&self) -> bool {
        self.level.is_some()
            || self.quality.is_some()
            || self.count.is_some()
            || self.corruption.is_some()
    }

    fn validate(&self) -> Result<(), AppError> {
        if self.is_empty() {
            return Err(AppError::InvalidInput(
                "gem update requires at least one field".to_owned(),
            ));
        }
        if let Some(level) = self.level
            && !(1..=MAX_GEM_LEVEL).contains(&level)
        {
            return Err(AppError::InvalidInput(format!(
                "gem level {level} is not in 1..={MAX_GEM_LEVEL}"
            )));
        }
        if let Some(quality) = self.quality
            && quality > MAX_GEM_QUALITY
        {
            return Err(AppError::InvalidInput(format!(
                "gem quality {quality} is not in 0..={MAX_GEM_QUALITY}"
            )));
        }
        if let Some(count) = self.count {
            validate_count("gem count", count)?;
        }
        if let PatchField::Set(mines) = self.skill_mine_count {
            validate_count("skill mine count", mines)?;
        }
        if let PatchField::Set(stages) = self.skill_stage_count {
            validate_count("skill stage count", stages)?;
        }
        Ok(())
    }

    fn apply_to(self, gem: &mut GemSpec) {
        gem.level = self.level.or(gem.level);
        gem.quality = self.quality.or(gem.quality);
        gem.count = self.count.unwrap_or(gem.count);
        self.skill_mine_count.apply_to(&mut gem.skill_mine_count);
        self.skill_stage_count.apply_to(&mut gem.skill_stage_count);
        gem.enable_global1 = self.enable_global1.unwrap_or(gem.enable_global1);
        gem.enable_global2 = self.enable_global2.unwrap_or(gem.enable_global2);
        if let Some(corruption) = self.corruption {
            corruption.apply_to(gem);
        }
    }
}

/// Fields to update on a skill group. `None` / [`PatchField::Keep`] leaves a field unchanged.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillGroupUpdate {
    /// New user label. [`PatchField::Clear`] or blank clears it.
    #[serde(default)]
    pub label: PatchField<String>,
    /// New socket slot. [`PatchField::Clear`] or blank clears it.
    #[serde(default)]
    pub slot: PatchField<String>,
    /// New skill count override (`0..=999`). [`PatchField::Clear`] clears it.
    #[serde(default)]
    pub group_count: PatchField<u32>,
    /// New 1-based main active skill index (must be at least 1). The calculation clamps indexes
    /// above the group's active skill count.
    pub main_active_skill: Option<u32>,
    /// New weapon sets (`PoE` 2).
    pub weapon_sets: Option<SkillWeaponSets>,
}

impl SkillGroupUpdate {
    fn is_empty(&self) -> bool {
        self.label.is_keep()
            && self.slot.is_keep()
            && self.group_count.is_keep()
            && self.main_active_skill.is_none()
            && self.weapon_sets.is_none()
    }

    fn validate(&self) -> Result<(), AppError> {
        if self.is_empty() {
            return Err(AppError::InvalidInput(
                "skill group update requires at least one field".to_owned(),
            ));
        }
        if let PatchField::Set(group_count) = self.group_count {
            validate_count("group count", group_count)?;
        }
        if self.main_active_skill == Some(0) {
            return Err(AppError::InvalidInput(
                "main active skill must be at least 1".to_owned(),
            ));
        }
        Ok(())
    }
}

/// Returns whether changing the slot of `groups[group_index]` to `next_slot` must clear its
/// imbued support (because the group is now unsocketed or the new slot already has one).
fn should_clear_imbued_support(
    groups: &[SkillGroup],
    group_index: usize,
    next_slot: Option<&str>,
) -> bool {
    let group = &groups[group_index];
    if group.imbued_support.is_none() || group.slot.as_deref() == next_slot {
        return false;
    }
    let Some(target) = next_slot else {
        return true;
    };
    groups.iter().enumerate().any(|(index, other)| {
        index != group_index
            && other.slot.as_deref() == Some(target)
            && other.imbued_support.is_some()
    })
}

/// Validates a slot update on `groups[group_index]` and returns `(new_slot, clear_imbued)`.
fn resolve_slot_update(
    groups: &[SkillGroup],
    group_index: usize,
    slot_patch: PatchField<String>,
) -> Result<Option<(Option<String>, bool)>, AppError> {
    let group = groups
        .get(group_index)
        .ok_or_else(|| not_found(format_args!("skill group {group_index}")))?;
    let raw_slot = match slot_patch {
        PatchField::Keep => return Ok(None),
        PatchField::Clear => None,
        PatchField::Set(value) => Some(value),
    };
    let next_slot = trim_non_empty(raw_slot);
    if group.source.is_some() && next_slot != group.slot {
        return Err(AppError::InvalidInput(
            "a skill group from an item cannot change its slot".to_owned(),
        ));
    }
    let clear_imbued = should_clear_imbued_support(groups, group_index, next_slot.as_deref());
    Ok(Some((next_slot, clear_imbued)))
}

fn apply_group_fields(
    group: &mut SkillGroup,
    label: PatchField<String>,
    slot_change: Option<(Option<String>, bool)>,
    group_count: PatchField<u32>,
) {
    match label {
        PatchField::Keep => {}
        PatchField::Clear => group.label = None,
        PatchField::Set(value) => group.label = trim_non_empty(Some(value)),
    }
    if let Some((next_slot, clear_imbued)) = slot_change {
        group.slot = next_slot;
        if clear_imbued {
            group.imbued_support = None;
        }
    }
    group_count.apply_to(&mut group.group_count);
}

impl AppState {
    /// Updates editable calculation fields of a gem in the active skill set.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, `update` has no fields set, any numeric value is
    /// out of range, the skill group or gem does not exist, or an item or a passive grants the
    /// gem and `update` changes it.
    pub fn update_gem(
        &mut self,
        group_index: usize,
        gem_index: usize,
        update: GemUpdate,
    ) -> Result<(), AppError> {
        self.recorded(|state| {
            update.validate()?;
            let changes_gem = update.changes_gem();
            if changes_gem {
                state.check_gem_editable(group_index, gem_index)?;
            }
            if update.corruption.is_some() && state.active_build_ref()?.game != Game::Poe2 {
                return Err(AppError::InvalidInput(
                    "only PoE 2 gems have a corruption".to_owned(),
                ));
            }
            let gem = if changes_gem {
                skill_group_mut(state.active_build_mut()?, group_index)?
                    .gems
                    .get_mut(gem_index)
                    .ok_or_else(|| not_found(format_args!("gem {gem_index}")))?
            } else {
                state.choice_gem_mut(group_index, gem_index)?
            };
            update.apply_to(gem);
            Ok(())
        })
    }

    /// Updates editable metadata and calculation controls of a skill group in the active skill set.
    ///
    /// Changing the slot of a group clears its imbued support when the new slot is `None` or
    /// already holds an imbued support on another group. Item-generated groups cannot change slots.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, `update` has no fields set, any value is invalid,
    /// an item-generated group changes its slot, or the group or its active skill does not exist.
    pub fn update_skill_group(
        &mut self,
        group_index: usize,
        update: SkillGroupUpdate,
    ) -> Result<(), AppError> {
        self.recorded(|state| {
            update.validate()?;
            let doc = state.active_build_ref()?;
            let groups = active_skill_set_ref(doc).map_or(&[][..], |set| set.groups.as_slice());
            let slot_change = resolve_slot_update(groups, group_index, update.slot)?;
            let group = skill_group_mut(state.active_build_mut()?, group_index)?;
            apply_group_fields(group, update.label, slot_change, update.group_count);
            if let Some(weapon_sets) = update.weapon_sets {
                group.weapon_sets = weapon_sets;
            }
            if let Some(active) = update.main_active_skill {
                state.select_active_skill(group_index, active)?;
            }
            Ok(())
        })
    }
}
