//! Removing config inputs from the active config set.

use pob_core::build_xml::BuildDocument;

use super::{enemy_damage, existing_active_config_set_mut, write_input};
use crate::BuildError;
use crate::build_state::BuildState;

impl BuildState {
    /// Removes the config input with `name` from the active config set.
    ///
    /// Removing an absent name succeeds without recording an undo history entry.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or `name` is empty.
    pub fn remove_config_input(&mut self, name: &str) -> Result<(), BuildError> {
        self.recorded(|state| {
            let trimmed = name.trim();
            if trimmed.is_empty() {
                return Err(BuildError::InvalidInput("config name is empty".to_owned()));
            }
            remove_input(state.active_build_mut()?, trimmed);
            Ok(())
        })
    }
}

/// Removes an input. Removing a boss skill preset resets the enemy damage type, as upstream does.
pub(super) fn remove_input(doc: &mut BuildDocument, name: &str) {
    if name == enemy_damage::PRESET
        && let Some(damage_type) =
            enemy_damage::damage_type_input(None, enemy_damage::preset(doc), None)
    {
        write_input(doc, damage_type);
    }
    if let Some(set) = existing_active_config_set_mut(doc) {
        set.inputs.retain(|input| input.name() != name);
    }
}
