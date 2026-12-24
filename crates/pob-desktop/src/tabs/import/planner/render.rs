//! The controls of the build planner section and its popup.

use gpui::{
    AnyElement, Context, Font, IntoElement, Pixels, Render, TextRun, WeakEntity, Window, div,
    prelude::*, px,
};
use rubigo::{Button, Checkbox, Modal, Theme};

use super::PlannerSection;
use super::messages::PlannerMessage;
use crate::widgets::form::{
    FIELD_WIDTH, PARAGRAPH_MARGIN, actions_row, heading, labeled, muted, with_tooltip,
};

const SET_TIPS: [(&str, &str); 3] = [
    ("Tree", "Which passive tree to export"),
    ("Skill", "Which skill set to export"),
    ("Item", "Which item set to export"),
];
const GENERATED_TIP: &str = "For items without a note, generate a note that contains the current mods, item name and item base";
const SELECTED_TIP: &str = "Export a single .build file using the selected sets above.";
const LOADOUTS_TIP: &str =
    "Exports one file per loadout. The loadout name is appended to each filename.";

impl PlannerSection {
    fn render_names(&self, cx: &Context<Self>) -> impl IntoElement {
        actions_row()
            .mt(px(PARAGRAPH_MARGIN))
            .child(labeled(
                "Build name",
                div().w(px(FIELD_WIDTH)).child(self.name.clone()),
                cx,
            ))
            .child(labeled(
                "Author name",
                div().w(px(FIELD_WIDTH)).child(self.author.clone()),
                cx,
            ))
    }

    fn render_sets(&self, window: &Window, cx: &Context<Self>) -> impl IntoElement {
        let widths = self.sets_key.as_ref().map_or([px(46.); 3], |sets| {
            sets.each_ref().map(|entries| {
                select_width(entries.iter().map(|(_, name)| name.as_str()), window, cx)
            })
        });
        actions_row().children(self.set_selects.iter().zip(SET_TIPS).zip(widths).map(
            |((select, (label, tip)), width)| {
                with_tooltip(
                    ("planner-set-tip", label.len()),
                    tip,
                    labeled(label, div().w(width).child(select.clone()), cx),
                )
            },
        ))
    }

    fn render_path(&self, cx: &Context<Self>) -> impl IntoElement {
        let path_row = if self.show_full_path {
            labeled("Path", self.path_input.clone(), cx)
        } else {
            muted(format!("Save location: {}", self.display_path(cx)), cx).my(px(PARAGRAPH_MARGIN))
        };
        div().flex().flex_col().child(path_row).child(
            actions_row()
                .child(with_tooltip(
                    "planner-open-folder-tip",
                    "Open the BuildPlanner export folder.",
                    Button::new("planner-open-folder", "Open Folder")
                        .on_click(cx.listener(|this, _, _, cx| this.open_folder(cx))),
                ))
                .child(with_tooltip(
                    "planner-full-path-tip",
                    "Show and edit the full save path.",
                    Checkbox::new("planner-full-path", "Show full path", self.show_full_path)
                        .label_before()
                        .on_change(cx.listener(|this, show: &bool, _, cx| {
                            this.set_show_full_path(*show, cx);
                        })),
                )),
        )
    }

    fn render_exports(&self, cx: &Context<Self>) -> impl IntoElement {
        let cannot_export = self.path.is_empty();
        actions_row()
            .child(with_tooltip(
                "planner-export-selected-tip",
                SELECTED_TIP,
                Button::new("planner-export-selected", "Export Selected Sets")
                    .disabled(cannot_export)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.export(super::ExportKind::Selected, cx);
                    })),
            ))
            .child(with_tooltip(
                "planner-export-loadouts-tip",
                LOADOUTS_TIP,
                Button::new("planner-export-loadouts", "Export All Loadouts")
                    .disabled(cannot_export)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.export(super::ExportKind::Loadouts, cx);
                    })),
            ))
    }

    /// The popup with the result of the last action: Ok, or Overwrite and Cancel when an export
    /// waits for the answer.
    #[must_use]
    pub fn dialog(&self, this: &WeakEntity<Self>) -> Option<AnyElement> {
        let PlannerMessage {
            title,
            text,
            is_error,
        } = self.message.as_ref()?;
        let close = this.clone();
        let mut modal = Modal::new("planner-message", *title)
            .w(px(520.))
            .on_close(move |_, cx| {
                let _ = close.update(cx, Self::close_message);
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .when(*is_error, |el| {
                        el.text_color(crate::widgets::colors::danger())
                    })
                    .children(
                        text.split('\n')
                            .map(|line| div().min_h(px(18.)).child(line.to_owned())),
                    ),
            );
        if self.pending_export.is_some() {
            let confirm = this.clone();
            let cancel = this.clone();
            modal = modal
                .footer(
                    Button::new("planner-overwrite", "Overwrite").on_click(move |_, _, cx| {
                        let _ = confirm.update(cx, Self::overwrite);
                    }),
                )
                .footer(
                    Button::new("planner-cancel", "Cancel").on_click(move |_, _, cx| {
                        let _ = cancel.update(cx, Self::close_message);
                    }),
                );
        } else {
            let ok = this.clone();
            modal = modal.footer(Button::new("planner-ok", "Ok").primary().on_click(
                move |_, _, cx| {
                    let _ = ok.update(cx, Self::close_message);
                },
            ));
        }
        Some(modal.into_any_element())
    }
}

impl Render for PlannerSection {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let generated = self
            .session
            .read(cx)
            .build()
            .is_some_and(|b| b.build_planner.generated_item_text);
        div()
            .flex()
            .flex_col()
            .child(heading("In-game build planner"))
            .child(div().my(px(PARAGRAPH_MARGIN)).child(
                "Export this build as a .build file for the in-game build planner, or import a \
                 tree or skills from one.",
            ))
            .child(muted(
                "Each file contains one passive tree, one skill set, and one item set.",
                cx,
            ))
            .child(self.render_names(cx))
            .child(self.render_sets(window, cx))
            .child(with_tooltip(
                "planner-generated-tip",
                GENERATED_TIP,
                Checkbox::new(
                    "planner-generated",
                    "Generated text for empty item notes",
                    generated,
                )
                .on_change(cx.listener(|this, on: &bool, _, cx| {
                    let on = *on;
                    this.session.update(cx, |session, cx| {
                        session.set_planner_generated_item_text(on, cx);
                    });
                })),
            ))
            .child(labeled("Description:", self.render_description(cx), cx))
            .child(self.render_path(cx))
            .child(self.render_exports(cx))
            .child(self.render_imports(cx))
    }
}

fn select_width<'a>(
    names: impl Iterator<Item = &'a str>,
    window: &Window,
    cx: &Context<PlannerSection>,
) -> Pixels {
    let theme = Theme::get(cx);
    let font = Font {
        family: theme.text.family.clone(),
        ..Font::default()
    };
    let text_width = names
        .flat_map(str::lines)
        .map(|name| {
            let run = TextRun {
                len: name.len(),
                font: font.clone(),
                color: theme.colors.text,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            window
                .text_system()
                .shape_line(name.to_owned().into(), theme.text.size, &[run], None)
                .width
        })
        .fold(px(16.), Pixels::max);
    (text_width + theme.space.input_x * 2. + theme.space.sm + px(10.)).ceil()
}
