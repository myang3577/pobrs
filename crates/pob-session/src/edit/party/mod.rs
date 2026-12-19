//! The edits of the Party tab.

#[cfg(test)]
mod tests;

use crate::SessionError;

use pob_core::build_xml::{PartyBox, PartyDestination};

use crate::{BuildSession, BuildView};

/// An edit to the active build’s party settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PartyEdit {
    /// Replaces the text of the box with the build file name `name`.
    Text {
        /// Name of the box, such as `Aura`.
        name: String,
        /// New text.
        text: String,
    },
    /// Selects the destination with the label `destination`.
    Destination {
        /// Label, such as `All`.
        destination: String,
    },
    /// Sets whether an import appends.
    Append {
        /// New value.
        value: bool,
    },
    /// Sets whether the tab shows the text of the boxes.
    ShowAdvancedTools {
        /// New value.
        value: bool,
    },
    /// Imports the buffs that a build exports, from its XML or share code.
    Import {
        /// XML or share code.
        input: String,
    },
    /// Empties the boxes of the destination.
    Clear,
    /// Turns the effects off ("Disable Party Effects") or on ("Rebuild All").
    Effects {
        /// Whether the effects apply.
        enabled: bool,
    },
    /// Sets whether a save exports the buffs of the build ("Export Support").
    ExportSupport {
        /// New value.
        value: bool,
    },
}

impl BuildSession {
    /// Applies a change to the active build's party settings.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn edit_party(&self, edit: PartyEdit) -> Result<BuildView, SessionError> {
        self.edit(|state| match edit {
            PartyEdit::Text { name, text } => {
                let b = PartyBox::from_xml_name(&name).ok_or_else(|| unknown("box", &name))?;
                state.set_party_text(b, text)
            }
            PartyEdit::Destination { destination } => {
                let d = PartyDestination::from_label(&destination)
                    .ok_or_else(|| unknown("destination", &destination))?;
                state.set_party_destination(d)
            }
            PartyEdit::Append { value } => state.set_party_append(value),
            PartyEdit::ShowAdvancedTools { value } => state.set_party_show_advanced_tools(value),
            PartyEdit::Import { input } => state.import_party(&input),
            PartyEdit::Clear => state.clear_party(),
            PartyEdit::Effects { enabled } => state.set_party_effects_enabled(enabled),
            PartyEdit::ExportSupport { value } => state.set_party_export_support(value),
        })
    }
}

fn unknown(kind: &str, name: &str) -> pob_build::BuildError {
    pob_build::BuildError::InvalidInput(format!("unknown party {kind} '{name}'"))
}
