//! Edits of the Party tab (upstream `PartyTab.lua`).

#[cfg(test)]
mod tests;

use pob_core::Game;
use pob_core::build_xml::{
    PartyBox, PartyDestination, PartyImportError, PartySection, import_party_buffs,
};
use pob_core::codec::decode_share_code;

use super::BuildState;
use super::sets::is_json;
use crate::BuildError;

impl BuildState {
    fn edit_party(&mut self, edit: impl FnOnce(&mut PartySection)) -> Result<(), BuildError> {
        self.recorded(|state| {
            edit(&mut state.active_build_mut()?.party);
            Ok(())
        })
    }

    /// Replaces the text of a box of the Party tab. The effects follow the text.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported.
    pub fn set_party_text(&mut self, party_box: PartyBox, text: String) -> Result<(), BuildError> {
        self.edit_party(|party| party.set_text(party_box, text))
    }

    /// Sets the boxes that an import and "Clear" change.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported.
    pub fn set_party_destination(
        &mut self,
        destination: PartyDestination,
    ) -> Result<(), BuildError> {
        self.edit_party(|party| party.destination = destination)
    }

    /// Sets whether an import appends to the boxes.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported.
    pub fn set_party_append(&mut self, append: bool) -> Result<(), BuildError> {
        self.edit_party(|party| party.append = append)
    }

    /// Sets whether the tab shows the text of the boxes ("Show Advanced Info").
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported.
    pub fn set_party_show_advanced_tools(&mut self, show: bool) -> Result<(), BuildError> {
        self.edit_party(|party| party.show_advanced_tools = show)
    }

    /// Imports the buffs that another build exports, from its XML or its share code.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the share code does not decode, or the XML is
    /// not a build of the game of the active build.
    pub fn import_party(&mut self, input: &str) -> Result<(), BuildError> {
        let trimmed = input.trim();
        if is_json(trimmed) {
            return Err(BuildError::InvalidInput(
                "A build planner file has no party effects.".to_owned(),
            ));
        }
        let xml = if trimmed.starts_with('<') {
            trimmed.to_owned()
        } else {
            decode_share_code(trimmed).map_err(BuildError::ShareCode)?
        };
        self.recorded(|state| {
            let doc = state.active_build_mut()?;
            let game = doc.game;
            import_party_buffs(&mut doc.party, game, &xml).map_err(|err| {
                BuildError::InvalidInput(match (game, err) {
                    (Game::Poe1, err) => err.to_string(),
                    (Game::Poe2, PartyImportError::Xml(err)) => {
                        format!("Error loading import code: {err}")
                    }
                    (Game::Poe2, err @ PartyImportError::WrongRoot { .. }) => {
                        format!("Error parsing import code: {err}")
                    }
                })
            })
        })
    }

    /// Empties the boxes of the destination ("Clear").
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported.
    pub fn clear_party(&mut self) -> Result<(), BuildError> {
        self.edit_party(PartySection::clear)
    }

    /// Turns the effects of the boxes off ("Disable Party Effects") or on again ("Rebuild All").
    /// The text stays.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported.
    pub fn set_party_effects_enabled(&mut self, enabled: bool) -> Result<(), BuildError> {
        self.edit_party(|party| party.effects_enabled = enabled)
    }

    /// Sets whether the build exports its buffs for party members ("Export Support" of the
    /// Import/Export tab). A save then writes them.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported.
    pub fn set_party_export_support(&mut self, export: bool) -> Result<(), BuildError> {
        self.recorded(|state| {
            state.active_build_mut()?.set_export_party(export);
            Ok(())
        })
    }
}
