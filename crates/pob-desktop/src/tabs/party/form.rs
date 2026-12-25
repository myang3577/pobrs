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

const EXPORT_HINT: &str = "Ask them to turn on \"Export as a party support build\" under Share \
                           and send you the code. Their auras and curses will then apply to \
                           your build.";
const DESTINATION_TIP: &str = "What to import or clear. Build codes don't include link skills yet.";
const APPEND_TIP: &str = "Import on top of the current effects instead of replacing them. \
                          Curses and links are always replaced.";
const CLEAR_TIP: &str = "Clear the selected effects.";
const DETAILS_TIP: &str = "See or edit the raw stats behind each effect. Only edit these if you \
                           know the format.";
const TURN_OFF_TIP: &str = "Stop applying these effects without deleting them. \"Rebuild all\" \
                            turns them back on.";
const REBUILD_TIP: &str = "Turn effects back on and apply any edits.";
const PRIORITY_HINT: &str = "If you share an aura, the stronger one applies. Your curses take \
                             priority over party members' curses. See Calcs for everything that \
                             applies.";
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
                    Checkbox::new("party-append", "Keep current effects", party.append).on_change(
                        cx.listener(|tab, &value, _, cx| {
                            tab.edit(PartyEdit::Append { value }, cx);
                        }),
                    ),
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
                "These effects apply to your build.",
                Theme::get(cx).colors.text,
            )
        } else {
            (
                "Party effects are off and don't apply to your build.",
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
                                        "Show details",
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
