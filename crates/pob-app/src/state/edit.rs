//! Edits of the active build and its export.

use pob_core::build_xml::{BuildDocument, ConfigInput, ConfigSet, SkillSet, TreeSpec};
use pob_core::codec::encode_share_code;

use super::AppState;
use crate::AppError;
use crate::evaluate::active_spec;
use crate::export::build_to_xml;

/// The active spec. Spec IDs are 1-based positions. An unknown ID selects the first spec.
fn active_spec_mut(doc: &mut BuildDocument) -> Option<&mut TreeSpec> {
    let index = usize::try_from(doc.active_spec.saturating_sub(1))
        .ok()
        .filter(|&index| index < doc.specs.len())
        .unwrap_or(0);
    doc.specs.get_mut(index)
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

/// The active config set. It creates an empty set when the build has none.
fn active_config_set_mut(doc: &mut BuildDocument) -> &mut ConfigSet {
    if doc.config_sets.is_empty() {
        doc.config_sets.push(ConfigSet {
            id: doc.active_config_set,
            title: None,
            inputs: Vec::new(),
            placeholders: Vec::new(),
        });
    }
    let index = doc
        .config_sets
        .iter()
        .position(|set| set.id == doc.active_config_set)
        .unwrap_or(0);
    &mut doc.config_sets[index]
}

fn not_found(what: impl std::fmt::Display) -> AppError {
    AppError::NotFound(what.to_string())
}

impl AppState {
    fn active_build_mut(&mut self) -> Result<&mut BuildDocument, AppError> {
        self.build
            .as_mut()
            .map(|(doc, _)| doc)
            .ok_or(AppError::NoActiveBuild)
    }

    fn active_build_ref(&self) -> Result<&BuildDocument, AppError> {
        self.active_build().ok_or(AppError::NoActiveBuild)
    }

    /// Allocates a passive node of the active spec, or unallocates it. Returns the new state.
    ///
    /// Unallocating a mastery node removes its effect. The call does not check connectivity.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the build has no passive spec, or loaded game
    /// data has no node with this ID.
    pub fn toggle_passive_node(&mut self, node_id: u32) -> Result<bool, AppError> {
        let doc = self.active_build_ref()?;
        let game = doc.game;
        let spec_version = active_spec(doc).and_then(|spec| spec.tree_version.as_deref());
        if let Some(bundle) = self.bundle(game)
            && bundle
                .tree_for_version(spec_version)
                .node(node_id)
                .is_none()
        {
            return Err(not_found(format_args!("passive node {node_id}")));
        }
        let spec = active_spec_mut(self.active_build_mut()?)
            .ok_or_else(|| not_found("passive tree spec"))?;
        if let Some(position) = spec.nodes.iter().position(|&id| id == node_id) {
            spec.nodes.remove(position);
            spec.mastery_effects
                .retain(|&(mastery, _)| mastery != node_id);
            return Ok(false);
        }
        spec.nodes.push(node_id);
        Ok(true)
    }

    /// Enables or disables a skill group of the active skill set. Returns the new state.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the group does not exist.
    pub fn toggle_skill_group(&mut self, group_index: usize) -> Result<bool, AppError> {
        let group = active_skill_set_mut(self.active_build_mut()?)
            .and_then(|set| set.groups.get_mut(group_index))
            .ok_or_else(|| not_found(format_args!("skill group {group_index}")))?;
        group.enabled = !group.enabled;
        Ok(group.enabled)
    }

    /// Enables or disables a gem of a skill group of the active skill set. Returns the new state.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the group or gem does not exist.
    pub fn toggle_gem(&mut self, group_index: usize, gem_index: usize) -> Result<bool, AppError> {
        let gem = active_skill_set_mut(self.active_build_mut()?)
            .and_then(|set| set.groups.get_mut(group_index))
            .and_then(|group| group.gems.get_mut(gem_index))
            .ok_or_else(|| {
                not_found(format_args!("gem {gem_index} of skill group {group_index}"))
            })?;
        gem.enabled = !gem.enabled;
        Ok(gem.enabled)
    }

    /// Sets a boolean config input of the active config set. It adds the input when it is new.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the name is empty.
    pub fn set_config_bool(&mut self, name: String, value: bool) -> Result<(), AppError> {
        self.set_config_input(ConfigInput::Bool { name, value })
    }

    /// Sets a number config input of the active config set. It adds the input when it is new.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the name is empty, or the value is not finite.
    pub fn set_config_number(&mut self, name: String, value: f64) -> Result<(), AppError> {
        if !value.is_finite() {
            return Err(AppError::InvalidInput(format!(
                "config value '{name}' must be a finite number"
            )));
        }
        self.set_config_input(ConfigInput::Number { name, value })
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
        self.active_build_mut()?.notes = (!notes.trim().is_empty()).then_some(notes);
        Ok(())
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
