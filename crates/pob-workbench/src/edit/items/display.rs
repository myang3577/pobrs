//! The display item of the Items tab.

use crate::WorkbenchError;

use pob_build::BuildState;

use crate::{BuildView, Workbench};

impl Workbench {
    /// Opens an item from the build in the display editor.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn open_build_item(&self, item_id: u32) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.open_build_item(item_id))
    }

    /// Opens item text in the display editor.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn open_item_text(&self, raw_text: &str) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.open_item_text(raw_text))
    }

    /// Updates the item text in the display editor.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn set_display_item_text(&self, raw_text: &str) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.set_display_item_text(raw_text))
    }

    /// Closes the display editor and discards its unsaved edits.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn close_display_item(&self) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| {
            state.close_display_item();
            Ok(())
        })
    }

    /// Saves the item in the display editor to the build.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn save_display_item(&self) -> Result<BuildView, WorkbenchError> {
        self.edit(BuildState::save_display_item)
    }
}
