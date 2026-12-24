//! Config input and custom modifier block edits of the active build.

mod custom_mods;
#[cfg(test)]
mod custom_mods_tests;
mod enemy_damage;
mod limit;
mod mod_browser;
#[cfg(test)]
mod mod_browser_tests;
mod mod_lines;
mod options;
mod preview;
mod remove;
#[cfg(test)]
mod tests;

pub use custom_mods::CustomModifierInput;
pub(crate) use mod_browser::ModBrowserCache;
pub use mod_browser::ModBrowserEntry;
pub use mod_lines::check_custom_mod_lines;
pub use options::{ConfigChoiceView, ConfigHeadingView, ConfigOptionView, ConfigSectionView};
use pob_core::build_xml::{BuildDocument, ConfigInput, ConfigSet, Unmodeled};

use super::BuildState;
use crate::BuildError;

/// The legacy config input name that holds custom modifier lines.
pub(super) const CUSTOM_MODS_INPUT: &str = "customMods";

/// The active config set, if the build has at least one.
pub(super) fn existing_active_config_set_mut(doc: &mut BuildDocument) -> Option<&mut ConfigSet> {
    let index = doc
        .config_sets
        .iter()
        .position(|set| set.id == doc.active_config_set)
        .unwrap_or(0);
    doc.config_sets.get_mut(index)
}

/// The active config set. It creates an empty set when the build has none.
pub(in crate::build_state) fn active_config_set_mut(doc: &mut BuildDocument) -> &mut ConfigSet {
    if doc.config_sets.is_empty() {
        doc.config_sets.push(ConfigSet {
            id: doc.active_config_set,
            title: None,
            inputs: Vec::new(),
            placeholders: Vec::new(),
            custom_modifier_blocks: Vec::new(),
            unmodeled: Unmodeled::default(),
        });
    }
    let index = doc
        .config_sets
        .iter()
        .position(|set| set.id == doc.active_config_set)
        .unwrap_or(0);
    &mut doc.config_sets[index]
}

fn write_input(doc: &mut BuildDocument, input: ConfigInput) {
    let set = active_config_set_mut(doc);
    match set.inputs.iter_mut().find(|old| old.name() == input.name()) {
        Some(old) => *old = input,
        None => set.inputs.push(input),
    }
}

impl BuildState {
    /// Sets a boolean config input of the active config set. It adds the input when it is new.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the name is empty.
    pub fn set_config_bool(&mut self, name: String, value: bool) -> Result<(), BuildError> {
        self.recorded(|state| state.set_config_input(ConfigInput::Bool { name, value }))
    }

    /// Sets a number config input of the active config set. It adds the input when it is new.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the name is empty, or the value is not finite.
    pub fn set_config_number(&mut self, name: String, value: f64) -> Result<(), BuildError> {
        self.recorded(|state| {
            if !value.is_finite() {
                return Err(BuildError::InvalidInput(format!(
                    "config value '{name}' must be a finite number"
                )));
            }
            state.set_config_input(ConfigInput::Number { name, value })
        })
    }

    /// Sets a text config input of the active config set. It adds the input when it is new.
    ///
    /// Rejects `customMods`; edit custom modifier blocks through
    /// [`Self::set_custom_modifier_blocks`] instead so multi-block metadata stays intact.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the name is empty, or `name` is `customMods`.
    pub fn set_config_text(&mut self, name: &str, value: &str) -> Result<(), BuildError> {
        self.recorded(|state| {
            if name.trim() == CUSTOM_MODS_INPUT {
                return Err(BuildError::InvalidInput(
                    "edit custom modifiers through custom modifier blocks".to_owned(),
                ));
            }
            state.set_config_input(ConfigInput::Text {
                name: name.to_owned(),
                value: value.to_owned(),
            })
        })
    }

    fn set_config_input(&mut self, input: ConfigInput) -> Result<(), BuildError> {
        if input.name().trim().is_empty() {
            return Err(BuildError::InvalidInput("config name is empty".to_owned()));
        }
        let damage_type = match &input {
            ConfigInput::Text { name, value } if name == enemy_damage::PRESET => {
                let doc = self.active_build_ref()?;
                let previous = enemy_damage::preset(doc);
                enemy_damage::damage_type_input(self.game_data(doc.game), previous, Some(value))
            }
            _ => None,
        };
        let doc = self.active_build_mut()?;
        if let Some(damage_type) = damage_type {
            write_input(doc, damage_type);
        }
        write_input(doc, input);
        Ok(())
    }
}
