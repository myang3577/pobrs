//! Edits of the active build and its export.

use pob_core::Game;
use pob_core::build_xml::{
    BuildDocument, ConfigInput, ConfigSet, CustomModifierBlock, GemSpec, SkillGroup, SkillSet,
    TreeSpec,
};
use pob_core::codec::encode_share_code;

use super::AppState;
use super::gems::GemPick;
use super::passive_path::toggled_spec;
use crate::evaluate::{active_spec, diff_outputs};
use crate::export::build_to_xml;
use crate::{AppError, GameBundle, NodeDiffPreview, evaluate_build};

/// The config input that holds the custom modifier lines.
const CUSTOM_MODS_INPUT: &str = "customMods";

/// The active spec. Spec IDs are 1-based positions. An unknown ID selects the first spec.
pub(super) fn active_spec_mut(doc: &mut BuildDocument) -> Option<&mut TreeSpec> {
    let index = usize::try_from(doc.active_spec.saturating_sub(1))
        .ok()
        .filter(|&index| index < doc.specs.len())
        .unwrap_or(0);
    doc.specs.get_mut(index)
}

/// The active skill set. An unknown ID selects the first set.
pub(super) fn active_skill_set_ref(doc: &BuildDocument) -> Option<&SkillSet> {
    let index = doc
        .skill_sets
        .iter()
        .position(|set| set.id == doc.active_skill_set)
        .unwrap_or(0);
    doc.skill_sets.get(index)
}

/// The active skill set. An unknown ID selects the first set.
fn active_skill_set_mut(doc: &mut BuildDocument) -> Option<&mut SkillSet> {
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
fn ensure_active_skill_set_mut(doc: &mut BuildDocument) -> &mut SkillSet {
    if doc.skill_sets.is_empty() {
        doc.skill_sets.push(SkillSet {
            id: doc.active_skill_set,
            title: None,
            groups: Vec::new(),
        });
    }
    let index = doc
        .skill_sets
        .iter()
        .position(|set| set.id == doc.active_skill_set)
        .unwrap_or(0);
    &mut doc.skill_sets[index]
}

/// The active config set. It creates an empty set when the build has none.
fn active_config_set_mut(doc: &mut BuildDocument) -> &mut ConfigSet {
    if doc.config_sets.is_empty() {
        doc.config_sets.push(ConfigSet {
            id: doc.active_config_set,
            title: None,
            inputs: Vec::new(),
            placeholders: Vec::new(),
            custom_modifier_blocks: Vec::new(),
        });
    }
    let index = doc
        .config_sets
        .iter()
        .position(|set| set.id == doc.active_config_set)
        .unwrap_or(0);
    &mut doc.config_sets[index]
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
    pub(super) fn active_build_mut(&mut self) -> Result<&mut BuildDocument, AppError> {
        self.build
            .as_mut()
            .map(|(doc, _)| doc)
            .ok_or(AppError::NoActiveBuild)
    }

    pub(super) fn active_build_ref(&self) -> Result<&BuildDocument, AppError> {
        self.active_build().ok_or(AppError::NoActiveBuild)
    }

    pub(super) fn validate_node_exists(
        &self,
        doc: &BuildDocument,
        node_id: u32,
    ) -> Result<(), AppError> {
        let spec_version = active_spec(doc).and_then(|spec| spec.tree_version.as_deref());
        if let Some(bundle) = self.bundle(doc.game)
            && bundle
                .tree_for_version(spec_version)
                .node(node_id)
                .is_none()
        {
            return Err(not_found(format_args!("passive node {node_id}")));
        }
        Ok(())
    }

    /// Allocates a passive node of the active spec, or unallocates it. Returns the new state.
    ///
    /// Unallocating a node also unallocates the nodes that lose their link to the class start,
    /// and the effects of masteries among them. The class start cannot be unallocated. The
    /// allocation of a node does not check connectivity.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the build has no passive spec, loaded game
    /// data has no node with this ID, or the node is a class start.
    pub fn toggle_passive_node(&mut self, node_id: u32) -> Result<bool, AppError> {
        self.recorded(|state| {
            let doc = state.active_build_ref()?;
            state.validate_node_exists(doc, node_id)?;
            let (spec, allocated) = toggled_spec(state, doc, node_id)?;
            *active_spec_mut(state.active_build_mut()?)
                .ok_or_else(|| not_found("passive tree spec"))? = spec;
            Ok(allocated)
        })
    }

    /// Computes non-mutating stat deltas for toggling one passive node.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, no game data is loaded for the build's game,
    /// the build has no passive spec, or the node ID is unknown.
    pub fn preview_node_toggle(&self, node_id: u32) -> Result<NodeDiffPreview, AppError> {
        let doc = self.active_build_ref()?;
        let bundle = self
            .bundle(doc.game)
            .ok_or(AppError::BundleNotLoaded(doc.game))?;
        self.validate_node_exists(doc, node_id)?;
        let before = evaluate_build(doc, bundle)?;
        let (spec, allocated) = toggled_spec(self, doc, node_id)?;
        let mut preview_doc = doc.clone();
        *active_spec_mut(&mut preview_doc).ok_or_else(|| not_found("passive tree spec"))? = spec;
        let after = evaluate_build(&preview_doc, bundle)?;
        Ok(diff_outputs(node_id, allocated, &before, &after))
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
                include_in_full_dps: false,
                group_count: None,
                gems: Vec::new(),
            });
            Ok(())
        })
    }

    /// Removes a skill group from the active skill set and adjusts `main_socket_group`.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the group does not exist.
    pub fn remove_skill_group(&mut self, group_index: usize) -> Result<(), AppError> {
        self.recorded(|state| {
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
            Ok(())
        })
    }

    /// Adds a gem to a skill group of the active skill set. The gem is resolved by
    /// `pick.gem_id`, then `pick.skill_id`, then `pick.name`.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the gem name is empty, or the group does not
    /// exist.
    pub fn add_gem(
        &mut self,
        group_index: usize,
        pick: &GemPick<'_>,
        level: u32,
        quality: u32,
    ) -> Result<(), AppError> {
        self.recorded(|state| {
            let trimmed = pick.name.trim();
            if trimmed.is_empty() {
                return Err(AppError::InvalidInput("gem name is empty".to_owned()));
            }
            let game = state.active_build_ref()?.game;
            let ids = state.resolve_gem(
                game,
                &GemPick {
                    name: trimmed,
                    ..*pick
                },
            );
            let group = skill_group_mut(state.active_build_mut()?, group_index)?;
            let (gem_id, skill_id) = match ids {
                Some((gem, skill)) => (Some(gem), Some(skill)),
                None => (None, None),
            };
            group.gems.push(GemSpec {
                name_spec: trimmed.to_owned(),
                skill_id,
                gem_id,
                level: Some(level.clamp(1, 40)),
                quality: Some(quality.clamp(0, 100)),
                enabled: true,
                count: 1,
                enable_global1: true,
                enable_global2: true,
                ..GemSpec::default()
            });
            Ok(())
        })
    }

    /// Removes a gem from a skill group of the active skill set.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the skill group or gem does not exist.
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
            let next_main =
                next_main_active_skill_after_remove(state.bundle(doc.game), group, gem_index);
            let group = skill_group_mut(state.active_build_mut()?, group_index)?;
            group.gems.remove(gem_index);
            group.main_active_skill = next_main;
            Ok(())
        })
    }

    /// Updates the level and/or quality of a gem of a skill group in the active skill set.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, both `level` and `quality` are `None`, `level`
    /// is not in `1..=40`, `quality` is not in `0..=100`, or the group or gem does not exist.
    pub fn update_gem(
        &mut self,
        group_index: usize,
        gem_index: usize,
        level: Option<u32>,
        quality: Option<u32>,
    ) -> Result<(), AppError> {
        self.recorded(|state| {
            if level.is_none() && quality.is_none() {
                return Err(AppError::InvalidInput(
                    "gem update requires level or quality".to_owned(),
                ));
            }
            if let Some(level) = level
                && !(1..=40).contains(&level)
            {
                return Err(AppError::InvalidInput(format!(
                    "gem level {level} is not in 1..=40"
                )));
            }
            if let Some(quality) = quality
                && quality > 100
            {
                return Err(AppError::InvalidInput(format!(
                    "gem quality {quality} is not in 0..=100"
                )));
            }
            let gem = skill_group_mut(state.active_build_mut()?, group_index)?
                .gems
                .get_mut(gem_index)
                .ok_or_else(|| not_found(format_args!("gem {gem_index}")))?;
            if let Some(level) = level {
                gem.level = Some(level);
            }
            if let Some(quality) = quality {
                gem.quality = Some(quality);
            }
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
    /// Returns an error if no build is imported or the group or gem does not exist.
    pub fn toggle_gem(&mut self, group_index: usize, gem_index: usize) -> Result<bool, AppError> {
        self.recorded(|state| {
            let gem = active_skill_set_mut(state.active_build_mut()?)
                .and_then(|set| set.groups.get_mut(group_index))
                .and_then(|group| group.gems.get_mut(gem_index))
                .ok_or_else(|| {
                    not_found(format_args!("gem {gem_index} of skill group {group_index}"))
                })?;
            gem.enabled = !gem.enabled;
            Ok(gem.enabled)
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

    /// Sets a boolean config input of the active config set. It adds the input when it is new.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the name is empty.
    pub fn set_config_bool(&mut self, name: String, value: bool) -> Result<(), AppError> {
        self.recorded(|state| state.set_config_input(ConfigInput::Bool { name, value }))
    }

    /// Sets a number config input of the active config set. It adds the input when it is new.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the name is empty, or the value is not finite.
    pub fn set_config_number(&mut self, name: String, value: f64) -> Result<(), AppError> {
        self.recorded(|state| {
            if !value.is_finite() {
                return Err(AppError::InvalidInput(format!(
                    "config value '{name}' must be a finite number"
                )));
            }
            state.set_config_input(ConfigInput::Number { name, value })
        })
    }

    /// Sets a text config input of the active config set. It adds the input when it is new.
    ///
    /// Calculations read `customMods` through [`ConfigSet::effective_custom_mods`]. Enabled
    /// custom modifier blocks take priority over the input. So an edit of `customMods` replaces
    /// them: the edited text is the full custom modifier text. Disabled blocks stay.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the name is empty.
    pub fn set_config_text(&mut self, name: &str, value: &str) -> Result<(), AppError> {
        self.recorded(|state| {
            state.set_config_input(ConfigInput::Text {
                name: name.to_owned(),
                value: value.to_owned(),
            })?;
            if name == CUSTOM_MODS_INPUT {
                let blocks =
                    &mut active_config_set_mut(state.active_build_mut()?).custom_modifier_blocks;
                blocks.retain(|block| !block.enabled);
                // A set with blocks ignores the input, so the edited text needs an enabled block.
                if !value.is_empty() {
                    blocks.push(CustomModifierBlock {
                        title: "Default".to_owned(),
                        enabled: true,
                        text: value.to_owned(),
                    });
                }
            }
            Ok(())
        })
    }

    fn set_config_input(&mut self, input: ConfigInput) -> Result<(), AppError> {
        if input.name().trim().is_empty() {
            return Err(AppError::InvalidInput("config name is empty".to_owned()));
        }
        let set = active_config_set_mut(self.active_build_mut()?);
        match set.inputs.iter_mut().find(|old| old.name() == input.name()) {
            Some(old) => *old = input,
            None => set.inputs.push(input),
        }
        Ok(())
    }

    /// Replaces the notes of the active build. Blank notes remove them.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported.
    pub fn update_notes(&mut self, notes: String) -> Result<(), AppError> {
        self.recorded(|state| {
            state.active_build_mut()?.notes = (!notes.trim().is_empty()).then_some(notes);
            Ok(())
        })
    }

    /// Writes the active build as `PoB` XML. `BuildDocument::parse` reads it back.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported.
    pub fn export_build_xml(&self) -> Result<String, AppError> {
        Ok(build_to_xml(self.active_build_ref()?))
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
