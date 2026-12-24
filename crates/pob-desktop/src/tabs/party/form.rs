//! The import of a party member and the controls of all party effects.

use gpui::{Context, IntoElement, div, prelude::*, px, rgb};
use pob_session::{edit::party::PartyEdit, views::party_view::PartyView};
use rubigo::{Button, Checkbox, IconName, Panel, Theme};

use super::PartyTab;
use super::actions::{
    ClearPartyEffects, RebuildPartyEffects, TogglePartyDetails, TurnOffPartyEffects,
};
use crate::widgets::colors;
use crate::widgets::form::{actions_row, muted, with_tooltip};
use crate::widgets::stat_deltas::gold;

const EXPORT_HINT: &str = "The other player turns on \"Export as a party support build\" in Share \
                           and sends you the code. Then their auras and curses count for your \
                           build.";
const DESTINATION_TIP: &str = "The effects that Import and Clear change. A build code does not \
                               contain link skills now.";
const APPEND_TIP: &str = "Import adds to the effects that are here and does not replace them. New \
                          curses and links always replace the ones that are here.";
const CLEAR_TIP: &str = "Remove the imported effects of the chosen kind.";
const DETAILS_TIP: &str = "Show the stats that each effect adds, and change them without a new \
                           import. Edit a box only when you know its format. Otherwise use copy and \
                           paste, or an import.";
const TURN_OFF_TIP: &str = "Stop the effects, and keep their data. \"Rebuild all\" starts them \
                            again.";
const REBUILD_TIP: &str =
    "Read all boxes again, after you turned the effects off or changed a box.";
const PRIORITY_HINT: &str = "The strongest of two equal auras counts. Your curses count before the \
                             curses of a party member. The Calcs page shows all effects.";
/// Lowest width of the field for the code.
const CODE_WIDTH: f32 = 260.;
const DESTINATION_WIDTH: f32 = 200.;
const PARTY_COLOR: u32 = 0x69_cf_8f;

impl PartyTab {
    /// The panel that imports a party member.
    pub(super) fn import_panel(&self, party: &PartyView, cx: &Context<Self>) -> impl IntoElement {
        let code = self.code_box.read(cx);
        let state = code.state().map(|state| {
            let color = if state.valid {
                colors::ok()
            } else {
                colors::danger()
            };
            div()
                .debug_selector(|| "party-code-state".to_owned())
                .text_color(color)
                .child(state.text)
        });
        Panel::new("Add a party member")
            .icon(IconName::Users, rgb(PARTY_COLOR).into())
            .flex_none()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        actions_row()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(CODE_WIDTH))
                                    .child(self.code_box.clone()),
                            )
                            .child(
                                Button::new("party-import", code.import_label())
                                    .icon(IconName::Plus)
                                    .primary()
                                    .disabled(!code.can_import())
                                    .on_click(cx.listener(|tab, _, _, cx| {
                                        tab.submit_import(cx);
                                    })),
                            ),
                    )
                    .children(state)
                    .child(muted(EXPORT_HINT, cx))
                    .child(self.import_options(party, cx)),
            )
    }

    fn import_options(&self, party: &PartyView, cx: &Context<Self>) -> impl IntoElement {
        actions_row()
            .gap_x(px(16.))
            .child(
                with_tooltip(
                    "party-destination-tip",
                    DESTINATION_TIP,
                    self.destination.clone(),
                )
                .debug_selector(|| "party-destination".to_owned())
                .w(px(DESTINATION_WIDTH)),
            )
            .child(
                with_tooltip(
                    "party-append-tip",
                    APPEND_TIP,
                    Checkbox::new(
                        "party-append",
                        "Add to the effects that are here",
                        party.append,
                    )
                    .on_change(cx.listener(|tab, &value, _, cx| {
                        tab.edit(PartyEdit::Append { value }, cx);
                    })),
                )
                .debug_selector(|| "party-append".to_owned()),
            )
            .child(
                Button::new("party-clear", "Clear")
                    .icon(IconName::Trash2)
                    .tooltip(CLEAR_TIP)
                    .on_click(cx.listener(|tab, _, window, cx| {
                        tab.clear(&ClearPartyEffects, window, cx);
                    })),
            )
    }

    /// The panel that turns all effects on and off and shows their text.
    pub(super) fn effects_panel(party: &PartyView, cx: &Context<Self>) -> impl IntoElement {
        let (status, color) = if party.effects_enabled {
            (
                "The effects below count for your build.",
                Theme::get(cx).colors.text,
            )
        } else {
            (
                "The effects below are off. Your stats do not include them.",
                colors::danger(),
            )
        };
        Panel::new("Party effects")
            .icon(IconName::Sparkles, gold())
            .flex_none()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(div().text_color(color).child(status))
                    .child(muted(PRIORITY_HINT, cx))
                    .child(
                        actions_row()
                            .child(
                                Button::new("party-disable-effects", "Turn off")
                                    .icon(IconName::CircleMinus)
                                    .tooltip(TURN_OFF_TIP)
                                    .on_click(cx.listener(|tab, _, window, cx| {
                                        tab.turn_off(&TurnOffPartyEffects, window, cx);
                                    })),
                            )
                            .child(
                                Button::new("party-rebuild", "Rebuild all")
                                    .icon(IconName::RotateCcw)
                                    .tooltip(REBUILD_TIP)
                                    .on_click(cx.listener(|tab, _, window, cx| {
                                        tab.rebuild(&RebuildPartyEffects, window, cx);
                                    })),
                            )
                            .child(
                                with_tooltip(
                                    "party-advanced-tip",
                                    DETAILS_TIP,
                                    Checkbox::new(
                                        "party-advanced",
                                        "Show and edit the details",
                                        party.show_advanced_tools,
                                    )
                                    .on_change(cx.listener(
                                        |tab, _, window, cx| {
                                            tab.toggle_details(&TogglePartyDetails, window, cx);
                                        },
                                    )),
                                )
                                .debug_selector(|| "party-advanced".to_owned())
                                .ml(px(8.)),
                            ),
                    ),
            )
    }
}
