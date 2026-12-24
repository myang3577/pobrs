//! Config input and custom modifier block edits.

use crate::SessionError;

use pob_build::{BuildError, BuildState, CustomModifierInput, PreviewStatDelta};
use pob_data_gen::game_data::ConfigOptionValue;

use crate::{BuildSession, BuildView};

/// A value of a build configuration option.
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigValue {
    /// A boolean option.
    Bool {
        /// New value.
        value: bool,
    },
    /// A number option.
    Number {
        /// New value.
        value: f64,
    },
    /// A text option, such as the enemy boss tier.
    Text {
        /// New value.
        value: String,
    },
}

/// Sets a configuration option of the active config set of `state`.
pub(crate) fn set_config(
    state: &mut BuildState,
    name: String,
    value: ConfigValue,
) -> Result<(), BuildError> {
    match value {
        ConfigValue::Bool { value } => state.set_config_bool(name, value),
        ConfigValue::Number { value } => state.set_config_number(name, value),
        ConfigValue::Text { value } => state.set_config_text(&name, &value),
    }
}

impl BuildSession {
    /// Sets a configuration value in the active configuration set.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn set_config_input(
        &self,
        name: String,
        value: ConfigValue,
    ) -> Result<BuildView, SessionError> {
        self.edit(|state| set_config(state, name, value))
    }

    /// Clears a configuration value from the active configuration set.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn remove_config_input(&self, name: &str) -> Result<BuildView, SessionError> {
        self.edit(|state| state.remove_config_input(name))
    }

    /// Replaces the custom modifier blocks of the active configuration set.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn set_custom_modifier_blocks(
        &self,
        blocks: Vec<CustomModifierInput>,
    ) -> Result<BuildView, SessionError> {
        self.edit(|state| state.set_custom_modifier_blocks(blocks))
    }
}

impl BuildSession {
    /// The stat change of setting a config checkbox or list entry, without a change to the build.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn preview_config_value(
        &self,
        id: &str,
        value: ConfigOptionValue,
    ) -> Result<Vec<PreviewStatDelta>, SessionError> {
        self.lock()?
            .preview_config_value(id, value)
            .map_err(SessionError::from)
    }

    /// The stat change of toggling a custom modifier block, without a change to the build.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn preview_custom_mod_block(
        &self,
        index: usize,
        enabled: bool,
    ) -> Result<Vec<PreviewStatDelta>, SessionError> {
        self.lock()?
            .preview_custom_mod_block(index, enabled)
            .map_err(SessionError::from)
    }
}

#[cfg(test)]
mod tests;
