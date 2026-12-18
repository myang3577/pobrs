//! The Party import form and effect controls.

use gpui::{Context, IntoElement, div, prelude::*, px};
use pob_workbench::{edit::party::PartyEdit, views::party_view::PartyView};
use rubigo::{Button, Checkbox};

use super::PartyTab;
use crate::widgets::form::{actions_row, with_tooltip};

const DESTINATION_TIP: &str = "Destination for Import/clear\nCurrently Links Skills do not export";
const APPEND_TIP: &str = "This sets the import button to append to the current party lists instead of replacing them (curses will still replace)";
const CLEAR_TIP: &str = "Clears all the party tab imported data";
const ADVANCED_TIP: &str = "This shows the advanced info like what stats each aura/curse etc are adding, as well as enables the ability to edit them without a re-export\nDo not edit any boxes unless you know what you are doing, use copy/paste or import instead";
const DISABLE_TIP: &str = "Removes the effects of the supports, without removing the data\nUse \"rebuild all\" to apply the effects again";
const REBUILD_TIP: &str = "Reparse all the inputs in case they have been disabled or they have changed since loading the build or importing";

impl PartyTab {
    pub(super) fn import_form(&self, party: &PartyView, cx: &Context<Self>) -> impl IntoElement {
        let code = self.code_box.read(cx);
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(8.))
            .child(self.code_box.clone())
            .child(
                actions_row()
                    .child(
                        with_tooltip(
                            "party-destination-tip",
                            DESTINATION_TIP,
                            self.destination.clone(),
                        )
                        .debug_selector(|| "party-destination".to_owned())
                        .w(px(158.4)),
                    )
                    .child(
                        div().debug_selector(|| "party-import".to_owned()).child(
                            Button::new("party-import", code.import_label())
                                .disabled(!code.can_import())
                                .on_click(cx.listener(|tab, _, _, cx| {
                                    tab.submit_import(cx);
                                })),
                        ),
                    )
                    .child(
                        with_tooltip(
                            "party-append-tip",
                            APPEND_TIP,
                            Checkbox::new("party-append", "Append", party.append)
                                .label_before()
                                .on_change(cx.listener(|tab, &value, _, cx| {
                                    tab.edit(PartyEdit::Append { value }, cx);
                                })),
                        )
                        .debug_selector(|| "party-append".to_owned()),
                    )
                    .child(Self::action_button(
                        "party-clear",
                        "Clear",
                        CLEAR_TIP,
                        PartyEdit::Clear,
                        cx,
                    )),
            )
    }

    pub(super) fn effect_controls(party: &PartyView, cx: &Context<Self>) -> impl IntoElement {
        actions_row()
            .flex_none()
            .child(
                with_tooltip(
                    "party-advanced-tip",
                    ADVANCED_TIP,
                    Checkbox::new(
                        "party-advanced",
                        "Show Advanced Info",
                        party.show_advanced_tools,
                    )
                    .label_before()
                    .on_change(cx.listener(|tab, &value, _, cx| {
                        tab.edit(PartyEdit::ShowAdvancedTools { value }, cx);
                    })),
                )
                .debug_selector(|| "party-advanced".to_owned()),
            )
            .child(Self::action_button(
                "party-disable-effects",
                "Disable Party Effects",
                DISABLE_TIP,
                PartyEdit::Effects { enabled: false },
                cx,
            ))
            .child(Self::action_button(
                "party-rebuild",
                "Rebuild All",
                REBUILD_TIP,
                PartyEdit::Effects { enabled: true },
                cx,
            ))
    }

    fn action_button(
        id: &'static str,
        label: &'static str,
        tooltip: &'static str,
        edit: PartyEdit,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        with_tooltip(
            id,
            tooltip,
            Button::new(id, label)
                .on_click(cx.listener(move |tab, _, _, cx| tab.edit(edit.clone(), cx))),
        )
        .debug_selector(move || id.to_owned())
    }
}
