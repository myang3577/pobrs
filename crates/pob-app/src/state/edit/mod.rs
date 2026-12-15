//! Edits of the active build and its export.

mod preview;

use std::sync::Arc;

use pob_core::Game;
use pob_core::build_xml::{
    BuildDocument, GemSpec, SkillGroup, SkillSet, SkillWeaponSets, TreeSpec, Unmodelled,
};
use pob_core::codec::encode_share_code;

use super::AppState;
use super::gems::{GemPick, MAX_FORM_LEVEL, new_gem_defaults};
use crate::export::export_xml;
use crate::{AppError, GameBundle};

/// The active spec. Spec IDs are 1-based positions. An unknown ID selects the first spec.
pub(super) fn active_spec_mut(doc: &mut BuildDocument) -> Option<&mut TreeSpec> {
    let index = usize::try_from(doc.active_spec.saturating_sub(1))
        .ok()
        .filter(|&index| index < doc.specs.len())
        .unwrap_or(0);
    doc.specs.get_mut(index)
}

/// The active skill set. An unknown ID selects the first set.
pub(crate) fn active_skill_set_ref(doc: &BuildDocument) -> Option<&SkillSet> {
    let index = doc
        .skill_sets
        .iter()
        .position(|set| set.id == doc.active_skill_set)
        .unwrap_or(0);
    doc.skill_sets.get(index)
}

/// The active skill set. An unknown ID selects the first set.
pub(super) fn active_skill_set_mut(doc: &mut BuildDocument) -> Option<&mut SkillSet> {
    let index = doc
        .skill_sets
        .iter()
        .position(|set| set.id == doc.active_skill_set)
        .unwrap_or(0);
    doc.skill_sets.get_mut(index)
}

/// The number of `displaySkillList` entries the gem gives. `None` when it is unknown: the game
/// data is not loaded, the gem is not found, or the gem grants more than one effect (Vaal gems,
/// `additionalGrantedEffects`).
fn active_skill_count(bundle: Option<&GameBundle>, gem: &GemSpec) -> Option<u32> {
    if !gem.enabled {
        return Some(0);
    }
    let data = &bundle?.data;
    let gem_def = gem
        .gem_id
        .as_deref()
        .and_then(|id| data.gem_by_id(id))
        .or_else(|| data.gem_by_name(&gem.name_spec));
    if gem_def.is_some_and(|def| {
        def.secondary_granted_effect_id.is_some() || !def.additional_granted_effect_ids.is_empty()
    }) {
        return None;
    }
    let is_support = if let Some(skill) = gem
        .skill_id
        .as_deref()
        .and_then(|id| data.skill_by_id(id))
        .or_else(|| gem_def.and_then(|def| data.skill_for_gem(def)))
    {
        skill.is_support
    } else {
        gem_def?.is_support
    };
    Some(u32::from(!is_support))
}

/// The main active skill index after the gem is removed. The index is kept when the count of
/// active skills of any gem is unknown. The calculation limits the index.
fn next_main_active_skill_after_remove(
    bundle: Option<&GameBundle>,
    group: &SkillGroup,
    gem_index: usize,
) -> u32 {
    let counts: Option<Vec<u32>> = group
        .gems
        .iter()
        .map(|gem| active_skill_count(bundle, gem))
        .collect();
    let Some(counts) = counts else {
        return group.main_active_skill;
    };
    let mut main = group.main_active_skill;
    let active_up_to_gem: u32 = counts[..=gem_index].iter().sum();
    if counts[gem_index] > 0 && active_up_to_gem <= main {
        main = main.saturating_sub(counts[gem_index]);
    }
    let active_after: u32 = counts.iter().sum::<u32>() - counts[gem_index];
    main.min(active_after).max(1)
}

/// The main active skill of `group`, limited to its count of active skills when it has some, as
/// the calculation of upstream does (`CalcSetup.lua:2450-2452`). The index is kept when the count
/// is unknown.
fn limited_main_active_skill(bundle: Option<&GameBundle>, group: &SkillGroup) -> u32 {
    let counts: Option<Vec<u32>> = (group.gems.iter())
        .map(|gem| active_skill_count(bundle, gem))
        .collect();
    match counts.map(|counts| counts.iter().sum::<u32>()) {
        Some(count) if count > 0 => group.main_active_skill.min(count),
        _ => group.main_active_skill,
    }
}

/// The name to store as the imbued support of a group. See [`AppState::set_imbued_support`].
fn checked_imbued_support(
    doc: &BuildDocument,
    bundle: Option<&GameBundle>,
    group_index: usize,
    name: String,
) -> Result<String, AppError> {
    if doc.game != Game::Poe1 {
        return Err(AppError::InvalidInput(
            "only PoE 1 skill groups have an imbued support".to_owned(),
        ));
    }
    let groups = active_skill_set_ref(doc).map_or(&[][..], |set| set.groups.as_slice());
    let group = groups
        .get(group_index)
        .ok_or_else(|| not_found(format_args!("skill group {group_index}")))?;
    if group.source.is_some() {
        return Err(AppError::InvalidInput(
            "a skill group from an item cannot have an imbued support".to_owned(),
        ));
    }
    let Some(slot) = group.slot.as_deref() else {
        return Err(AppError::InvalidInput(
            "an imbued support needs a skill group that is socketed in a slot".to_owned(),
        ));
    };
    let slot_taken = groups.iter().enumerate().any(|(index, other)| {
        index != group_index
            && other.slot.as_deref() == Some(slot)
            && other.imbued_support.is_some()
    });
    if slot_taken {
        return Err(AppError::InvalidInput(format!(
            "slot '{slot}' already has an imbued support"
        )));
    }
    let Some(bundle) = bundle else {
        return Ok(name);
    };
    // Upstream matches the name with or without the " Support" suffix.
    let data = &bundle.data;
    data.gem_by_name(&format!("{name} Support"))
        .or_else(|| data.gem_by_name(&name))
        .filter(|gem| gem.is_support)
        .map(|gem| gem.name.clone())
        .ok_or_else(|| AppError::InvalidInput(format!("'{name}' is not a support gem")))
}

/// A skill group of the active skill set.
pub(super) fn skill_group_mut(
    doc: &mut BuildDocument,
    group_index: usize,
) -> Result<&mut SkillGroup, AppError> {
    active_skill_set_mut(doc)
        .and_then(|set| set.groups.get_mut(group_index))
        .ok_or_else(|| not_found(format_args!("skill group {group_index}")))
}

/// The active skill set, creating an empty one if the build has none.
pub(super) fn ensure_active_skill_set_mut(doc: &mut BuildDocument) -> &mut SkillSet {
    if doc.skill_sets.is_empty() {
        doc.skill_sets.push(SkillSet {
            id: doc.active_skill_set,
            title: None,
            groups: Vec::new(),
            unmodelled: Unmodelled::default(),
        });
    }
    let index = doc
        .skill_sets
        .iter()
        .position(|set| set.id == doc.active_skill_set)
        .unwrap_or(0);
    &mut doc.skill_sets[index]
}

pub(super) fn not_found(what: impl std::fmt::Display) -> AppError {
    AppError::NotFound(what.to_string())
}

pub(super) fn trim_non_empty(value: Option<String>) -> Option<String> {
    value.and_then(|raw| {
        let trimmed = raw.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_owned())
    })
}

impl AppState {
    pub(crate) fn active_build_mut(&mut self) -> Result<&mut BuildDocument, AppError> {
        self.build
            .as_mut()
            .map(|(doc, _)| doc)
            .ok_or(AppError::NoActiveBuild)
    }

    /// The loaded game data of the active build.
    pub(super) fn active_bundle(&self) -> Result<Arc<GameBundle>, AppError> {
        let game = self.active_build_ref()?.game;
        self.bundle_shared(game)
            .ok_or(AppError::BundleNotLoaded(game))
    }

    pub(crate) fn active_build_ref(&self) -> Result<&BuildDocument, AppError> {
        self.active_build().ok_or(AppError::NoActiveBuild)
    }

    /// Sets the 1-based main socket group of the active build.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the index is 0, or the group does not exist.
    pub fn set_main_socket_group(&mut self, main_socket_group: u32) -> Result<(), AppError> {
        self.recorded(|state| {
            let index = usize::try_from(main_socket_group)
                .ok()
                .and_then(|v| v.checked_sub(1))
                .ok_or_else(|| {
                    AppError::InvalidInput("main socket group must be at least 1".to_owned())
                })?;
            let doc = state.active_build_mut()?;
            let has_group = active_skill_set_mut(doc).is_some_and(|set| index < set.groups.len());
            if !has_group {
                return Err(not_found(format_args!("skill group {index}")));
            }
            doc.meta.main_socket_group = main_socket_group;
            Ok(())
        })
    }

    /// Appends a new enabled skill group to the active skill set.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported.
    pub fn add_skill_group(
        &mut self,
        label: Option<String>,
        slot: Option<String>,
    ) -> Result<(), AppError> {
        self.recorded(|state| {
            let set = ensure_active_skill_set_mut(state.active_build_mut()?);
            set.groups.push(SkillGroup {
                slot: trim_non_empty(slot),
                enabled: true,
                label: trim_non_empty(label),
                source: None,
                imbued_support: None,
                main_active_skill: 1,
                main_active_skill_calcs: 1,
                include_in_full_dps: false,
                group_count: None,
                weapon_sets: SkillWeaponSets::ALL,
                gems: Vec::new(),
                unmodelled: Unmodelled::default(),
            });
            Ok(())
        })
    }

    /// Removes a skill group from the active skill set and adjusts `main_socket_group` and the
    /// group of the Calcs tab.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the group does not exist, or an item or a passive
    /// grants it.
    pub fn remove_skill_group(&mut self, group_index: usize) -> Result<(), AppError> {
        self.recorded(|state| {
            state.check_deletable(group_index)?;
            let doc = state.active_build_mut()?;
            let set = active_skill_set_mut(doc)
                .filter(|set| group_index < set.groups.len())
                .ok_or_else(|| not_found(format_args!("skill group {group_index}")))?;
            set.groups.remove(group_index);
            let group_count = set.groups.len();
            let current =
                usize::try_from(doc.meta.main_socket_group.saturating_sub(1)).unwrap_or(0);
            if group_count == 0 || group_index == current {
                doc.meta.main_socket_group = 1;
            } else if group_index < current {
                doc.meta.main_socket_group = doc.meta.main_socket_group.saturating_sub(1).max(1);
            }
            // `SkillListControl:OnSelDelete`: the group of the Calcs tab after the deleted group
            // moves up.
            if usize::try_from(doc.calcs.skill_number).is_ok_and(|number| number > group_index + 1)
            {
                doc.calcs.skill_number -= 1;
            }
            Ok(())
        })
    }

    /// Adds a gem to a skill group of the active skill set. The gem is resolved by
    /// `pick.gem_id`, then `pick.skill_id`, then `pick.name`. A missing level or quality is the
    /// default of the Gem Options of the build, which for `PoE` 2 can also corrupt the gem.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the gem name is empty, the group does not exist,
    /// or an item or a passive grants the group (`PoE` 1).
    pub fn add_gem(
        &mut self,
        group_index: usize,
        pick: &GemPick<'_>,
        level: Option<u32>,
        quality: Option<u32>,
    ) -> Result<(), AppError> {
        self.recorded(|state| {
            let trimmed = pick.name.trim();
            if trimmed.is_empty() {
                return Err(AppError::InvalidInput("gem name is empty".to_owned()));
            }
            let doc = state.active_build_ref()?;
            let game = doc.game;
            let next_gem = active_skill_set_ref(doc)
                .and_then(|set| set.groups.get(group_index))
                .map_or(0, |group| group.gems.len());
            state.check_gem_editable(group_index, next_gem)?;
            let ids = state.resolve_gem(
                game,
                &GemPick {
                    name: trimmed,
                    ..*pick
                },
            );
            let defaults = ids.as_ref().and_then(|(gem_id, _)| {
                let data = &state.bundle(game)?.data;
                Some(new_gem_defaults(doc, data, data.gem_by_id(gem_id)?))
            });
            let (gem_id, skill_id) = match ids {
                Some((gem, skill)) => (Some(gem), Some(skill)),
                None => (None, None),
            };
            let mut gem = GemSpec {
                name_spec: trimmed.to_owned(),
                skill_id,
                gem_id,
                enabled: true,
                count: 1,
                enable_global1: true,
                enable_global2: true,
                ..GemSpec::default()
            };
            if let Some(defaults) = defaults {
                defaults.apply(&mut gem);
            }
            let fallback_quality = doc.gem_options.default_gem_quality;
            gem.level = Some(level.or(gem.level).unwrap_or(20).clamp(1, MAX_FORM_LEVEL));
            gem.quality = Some(quality.unwrap_or(fallback_quality).clamp(0, 100));
            skill_group_mut(state.active_build_mut()?, group_index)?
                .gems
                .push(gem);
            Ok(())
        })
    }

    /// Removes a gem from a skill group of the active skill set.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the skill group or gem does not exist, or an item
    /// or a passive grants the gem.
    pub fn remove_gem(&mut self, group_index: usize, gem_index: usize) -> Result<(), AppError> {
        self.recorded(|state| {
            let doc = state.active_build_ref()?;
            let group = active_skill_set_ref(doc)
                .and_then(|set| set.groups.get(group_index))
                .ok_or_else(|| not_found(format_args!("skill group {group_index}")))?;
            if gem_index >= group.gems.len() {
                return Err(not_found(format_args!(
                    "gem {gem_index} of skill group {group_index}"
                )));
            }
            state.check_gem_editable(group_index, gem_index)?;
            let next_main =
                next_main_active_skill_after_remove(state.bundle(doc.game), group, gem_index);
            let group = skill_group_mut(state.active_build_mut()?, group_index)?;
            group.gems.remove(gem_index);
            group.main_active_skill = next_main;
            Ok(())
        })
    }

    /// Sets whether a skill group is included in Full DPS.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the group does not exist.
    pub fn set_skill_group_full_dps(
        &mut self,
        group_index: usize,
        include_in_full_dps: bool,
    ) -> Result<(), AppError> {
        self.recorded(|state| {
            let group = skill_group_mut(state.active_build_mut()?, group_index)?;
            group.include_in_full_dps = include_in_full_dps;
            Ok(())
        })
    }

    /// Enables or disables a skill group of the active skill set. Returns the new state.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the group does not exist.
    pub fn toggle_skill_group(&mut self, group_index: usize) -> Result<bool, AppError> {
        self.recorded(|state| {
            let group = skill_group_mut(state.active_build_mut()?, group_index)?;
            group.enabled = !group.enabled;
            Ok(group.enabled)
        })
    }

    /// Enables or disables a gem of a skill group of the active skill set. Returns the new state.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the group or gem does not exist, or an item or a
    /// passive grants the gem.
    pub fn toggle_gem(&mut self, group_index: usize, gem_index: usize) -> Result<bool, AppError> {
        self.recorded(|state| {
            state.check_gem_editable(group_index, gem_index)?;
            let gem = active_skill_set_mut(state.active_build_mut()?)
                .and_then(|set| set.groups.get_mut(group_index))
                .and_then(|group| group.gems.get_mut(gem_index))
                .ok_or_else(|| {
                    not_found(format_args!("gem {gem_index} of skill group {group_index}"))
                })?;
            gem.enabled = !gem.enabled;
            let enabled = gem.enabled;
            let doc = state.active_build_ref()?;
            let main = active_skill_set_ref(doc)
                .and_then(|set| set.groups.get(group_index))
                .map(|group| limited_main_active_skill(state.bundle(doc.game), group));
            if let Some(main) = main {
                skill_group_mut(state.active_build_mut()?, group_index)?.main_active_skill = main;
            }
            Ok(enabled)
        })
    }

    /// Sets or clears the imbued support of a skill group of the active skill set. A blank name
    /// clears it. Like upstream, only a `PoE` 1 group that is socketed in a slot and does not come
    /// from an item can have one, and a slot holds at most one imbued support. With game data
    /// loaded, the name must be a support gem, and the gem name replaces it.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the group does not exist, or the name is set
    /// and breaks one of the rules above.
    pub fn set_imbued_support(
        &mut self,
        group_index: usize,
        imbued_support: Option<String>,
    ) -> Result<(), AppError> {
        self.recorded(|state| {
            let doc = state.active_build_ref()?;
            let name = match trim_non_empty(imbued_support) {
                Some(name) => Some(checked_imbued_support(
                    doc,
                    state.bundle(doc.game),
                    group_index,
                    name,
                )?),
                None => None,
            };
            skill_group_mut(state.active_build_mut()?, group_index)?.imbued_support = name;
            Ok(())
        })
    }

    /// Replaces the notes of the active build. Blank notes remove them.
    ///
    /// The UI calls this while the user types, so all changes of the notes between two other
    /// edits are one undo entry. The notes do not change the calculation, so it stays valid.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported.
    pub fn update_notes(&mut self, notes: String) -> Result<(), AppError> {
        let (doc, _) = self.build.as_mut().ok_or(AppError::NoActiveBuild)?;
        let notes = (!notes.trim().is_empty()).then_some(notes);
        if doc.notes != notes {
            self.history.record_notes(doc);
            doc.notes = notes;
        }
        Ok(())
    }

    /// Writes the active build as `PoB` XML with refreshed `<Spec><URL>` links and `<PlayerStat>`
    /// entries. `BuildDocument::parse` reads it back.
    ///
    /// The stats come from [`Self::evaluate_active_build`], which reuses the last calculation of
    /// the unchanged build. Without game data, the imported stats stay. When the calculation
    /// fails, the XML has no `<PlayerStat>` entries.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported.
    pub fn export_build_xml(&self) -> Result<String, AppError> {
        let doc = self.active_build_ref()?;
        Ok(export_xml(
            doc,
            self.bundle(doc.game),
            self.evaluate_active_build(),
        ))
    }

    /// Writes the active build as a `PoB` share code.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the compression fails.
    pub fn export_build_share_code(&self) -> Result<String, AppError> {
        encode_share_code(&self.export_build_xml()?).map_err(AppError::ShareCode)
    }
}
