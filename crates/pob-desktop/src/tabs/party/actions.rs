//! Commands of the Party tab.

use gpui::{Context, Window, actions};
use pob_session::edit::party::PartyEdit;

use super::PartyTab;

actions!(
    party,
    [
        /// Remove the imported party effects that the chosen kind includes.
        ClearPartyEffects,
        /// Stop the party effects, and keep their data.
        TurnOffPartyEffects,
        /// Read all party boxes again and turn the effects on.
        RebuildPartyEffects,
        /// Show or hide the text of the party boxes, which you can edit.
        TogglePartyDetails,
    ]
);

impl PartyTab {
    pub(crate) fn clear(&mut self, _: &ClearPartyEffects, _: &mut Window, cx: &mut Context<Self>) {
        self.edit(PartyEdit::Clear, cx);
    }

    pub(crate) fn turn_off(
        &mut self,
        _: &TurnOffPartyEffects,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit(PartyEdit::Effects { enabled: false }, cx);
    }

    pub(crate) fn rebuild(
        &mut self,
        _: &RebuildPartyEffects,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit(PartyEdit::Effects { enabled: true }, cx);
    }

    pub(crate) fn toggle_details(
        &mut self,
        _: &TogglePartyDetails,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shown = self
            .session
            .read(cx)
            .build()
            .is_some_and(|build| build.party.show_advanced_tools);
        self.edit(PartyEdit::ShowAdvancedTools { value: !shown }, cx);
    }
}
