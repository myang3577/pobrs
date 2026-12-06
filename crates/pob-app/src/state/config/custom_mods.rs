//! Multi-block custom modifier edits on the active config set.

use pob_core::build_xml::CustomModifierBlock;

use super::{CUSTOM_MODS_INPUT, active_config_set_mut, existing_active_config_set_mut};
use crate::AppError;
use crate::state::AppState;

impl AppState {
    /// Replaces the custom modifier blocks of the active config set and clears any legacy
    /// `customMods` input so calculations read the blocks via `effective_custom_mods`.
    ///
    /// An unchanged block list with no legacy `customMods` input records no undo history entry.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported.
    pub fn set_custom_modifier_blocks(
        &mut self,
        blocks: Vec<CustomModifierBlock>,
    ) -> Result<(), AppError> {
        self.recorded(|state| {
            let doc = state.active_build_mut()?;
            if blocks.is_empty() {
                if let Some(set) = existing_active_config_set_mut(doc) {
                    set.custom_modifier_blocks.clear();
                    set.inputs.retain(|input| input.name() != CUSTOM_MODS_INPUT);
                }
                return Ok(());
            }
            let set = active_config_set_mut(doc);
            set.custom_modifier_blocks = blocks;
            set.inputs.retain(|input| input.name() != CUSTOM_MODS_INPUT);
            Ok(())
        })
    }
}
