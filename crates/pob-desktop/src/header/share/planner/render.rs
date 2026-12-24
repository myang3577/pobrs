//! The controls of the section, from the name in the game to the result of the last action.

use gpui::{Context, Div, FontWeight, IntoElement, Render, Window, div, prelude::*, px};
use rubigo::{Button, Checkbox, IconName, Theme};

use super::PlannerSection;
use super::send::Status;
use crate::widgets::colors;
use crate::widgets::form::{actions_row, labeled, muted, with_tooltip};

const SET_LABELS: [&str; 3] = ["Tree", "Skills", "Gear"];
const NOTES_TIP: &str =
    "The game then shows the name, the base, and the mods of each item that has no note";
const LOADOUTS_TIP: &str = "Sends one build for each loadout, with the name of the loadout";

impl PlannerSection {
    /// The lists of the kinds that have more than one set.
    fn render_sets(&self, cx: &Context<Self>) -> Option<Div> {
        let lists = self.set_selects.iter().zip(&self.set_lists).zip(SET_LABELS);
        let shown: Vec<_> = lists
            .filter(|((_, list), _)| list.has_choice())
            .map(|((select, _), label)| {
                labeled(label, select.clone(), cx)
                    .debug_selector(move || format!("planner-set-{label}"))
                    .flex_1()
                    .min_w_0()
            })
            .collect();
        (!shown.is_empty()).then(|| div().flex().gap(px(8.)).children(shown))
    }

    fn render_send(&self, cx: &Context<Self>) -> Div {
        let build = self.session.read(cx).build();
        let has_loadouts = build.is_some_and(|build| build.sets.loadouts.len() > 1);
        let is_sending = matches!(self.status, Some(Status::Sending));
        let theme = Theme::get(cx);
        actions_row()
            .child(
                Button::new("planner-send", "Send to PoE 2")
                    .icon(IconName::ArrowRight)
                    .primary()
                    .disabled(is_sending)
                    .on_click(cx.listener(|this, _, _, cx| this.send(cx))),
            )
            .when(has_loadouts, |row| {
                row.child(
                    div()
                        .debug_selector(|| "planner-send-loadouts".to_owned())
                        .child(
                            Button::new("planner-send-loadouts", "Export all loadouts")
                                .tooltip(LOADOUTS_TIP)
                                .disabled(is_sending)
                                .on_click(cx.listener(|this, _, _, cx| this.send_loadouts(cx))),
                        ),
                )
            })
            .when(self.status.is_none(), |row| {
                row.child(
                    muted("Then open the Build Planner in the game.", cx)
                        .text_size(theme.text.small),
                )
            })
    }

    /// What became of the last action, with the answers to its question.
    fn render_status(&self, cx: &Context<Self>) -> Option<Div> {
        let status = self.status.as_ref()?;
        let color = if status.is_error() {
            colors::danger()
        } else if matches!(status, Status::Sent { .. }) {
            colors::ok()
        } else {
            Theme::get(cx).colors.text
        };
        let text = status.text();
        let lines = text.lines().map(|line| div().child(line.to_owned()));
        Some(
            div()
                .debug_selector(|| "planner-status".to_owned())
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(div().text_color(color).children(lines))
                .when(self.is_asking(), |el| {
                    el.child(
                        actions_row()
                            .child(
                                Button::new("planner-replace", "Replace")
                                    .on_click(cx.listener(|this, _, _, cx| this.replace(cx))),
                            )
                            .child(
                                Button::new("planner-keep", "Cancel")
                                    .on_click(cx.listener(|this, _, _, cx| this.clear_status(cx))),
                            ),
                    )
                })
                .when(status.wants_folder(), |el| {
                    el.child(
                        actions_row().child(
                            Button::new("planner-choose-folder", "Choose a folder\u{2026}")
                                .icon(IconName::FolderOpen)
                                .on_click(cx.listener(|this, _, _, cx| this.choose_folder(cx))),
                        ),
                    )
                }),
        )
    }

    /// The switch of the details, and the links to the folder.
    fn render_links(&self, cx: &Context<Self>) -> Div {
        let icon = if self.is_details_open {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        };
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .child(
                link(Button::new(
                    "planner-details",
                    "Author, description, and item notes",
                ))
                .icon(icon)
                .on_click(cx.listener(|this, _, _, cx| this.toggle_details(cx))),
            )
            .child(
                div()
                    .debug_selector(|| "planner-folder-links".to_owned())
                    .flex()
                    .flex_none()
                    .gap(px(12.))
                    .child(
                        link(Button::new("planner-open-folder", "Open folder"))
                            .on_click(cx.listener(|this, _, _, cx| this.open_folder(cx))),
                    )
                    .when(self.can_change_folder(cx), |el| {
                        el.child(
                            div()
                                .debug_selector(|| "planner-change-folder".to_owned())
                                .child(
                                    link(Button::new(
                                        "planner-change-folder",
                                        "Change folder\u{2026}",
                                    ))
                                    .on_click(cx.listener(|this, _, _, cx| this.choose_folder(cx))),
                                ),
                        )
                    }),
            )
    }

    fn render_details(&self, cx: &Context<Self>) -> Div {
        div()
            .debug_selector(|| "planner-details-fields".to_owned())
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(labeled("Author", self.author.clone(), cx))
            .child(labeled("Description", self.description.clone(), cx))
            .child(with_tooltip(
                "planner-item-notes-tip",
                NOTES_TIP,
                Checkbox::new(
                    "planner-item-notes",
                    "Write notes for items without one",
                    self.generates_item_notes(cx),
                )
                .on_change(cx.listener(|this, on: &bool, _, cx| {
                    let on = *on;
                    this.session.update(cx, |session, cx| {
                        session.set_planner_generated_item_text(on, cx);
                    });
                })),
            ))
    }
}

/// A button that looks like a link in the text.
fn link(button: Button) -> Button {
    button
        .compact()
        .px_0()
        .border_color(gpui::transparent_black())
        .bg(gpui::transparent_black())
}

impl Render for PlannerSection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .debug_selector(|| "planner-section".to_owned())
            .flex()
            .flex_col()
            .gap(px(10.))
            .pt(px(12.))
            .border_t_1()
            .border_color(Theme::get(cx).colors.hairline)
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .child("Send to the in-game planner"),
            )
            .child(labeled("Name in the game", self.name.clone(), cx))
            .children(self.render_sets(cx))
            .child(self.render_send(cx))
            .children(self.render_status(cx))
            .child(self.render_links(cx))
            .when(self.is_details_open, |el| el.child(self.render_details(cx)))
    }
}
