//! Tauri command for the edits of the Party tab.

#[cfg(test)]
mod tests;

use pob_core::build_xml::{PartyBox, PartyDestination};
use serde::Deserialize;
use tauri::State;

use crate::{BuildView, DesktopState, run_blocking};

/// An edit of the Party tab sent by the UI.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub(crate) enum PartyEdit {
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

impl DesktopState {
    pub(crate) fn edit_party(&self, edit: PartyEdit) -> Result<BuildView, String> {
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

fn unknown(kind: &str, name: &str) -> pob_app::AppError {
    pob_app::AppError::InvalidInput(format!("unknown party {kind} '{name}'"))
}

#[tauri::command]
pub(crate) async fn edit_party(
    edit: PartyEdit,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.edit_party(edit)).await
}
