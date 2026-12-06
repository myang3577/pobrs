//! Removing config inputs from the active config set.

use super::existing_active_config_set_mut;
use crate::AppError;
use crate::state::AppState;

impl AppState {
    /// Removes the config input with `name` from the active config set.
    ///
    /// Removing an absent name succeeds without recording an undo history entry.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or `name` is empty.
    pub fn remove_config_input(&mut self, name: &str) -> Result<(), AppError> {
        self.recorded(|state| {
            let trimmed = name.trim();
            if trimmed.is_empty() {
                return Err(AppError::InvalidInput("config name is empty".to_owned()));
            }
            let doc = state.active_build_mut()?;
            if let Some(set) = existing_active_config_set_mut(doc) {
                set.inputs.retain(|input| input.name() != trimmed);
            }
            Ok(())
        })
    }
}
