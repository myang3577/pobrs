//! Reusable `PoE` 2 `BuildPlanner` note editor modal for gems, items, and equipment slots.

pub(crate) mod markup;

use gpui::{
    Context, Entity, EventEmitter, Focusable, IntoElement, ParentElement, Render, Styled, Task,
    Window, div, prelude::*, px,
};
use pob_build::{PlannerNote, PlannerNoteTarget};
use rubigo::{Button, Modal, TextArea, Theme};

use self::markup::{insert_text_at_selection, render_color_markup_row, render_font_markup_row};
use crate::session::SessionController;
use rubigo::TextTooltip;

/// Events emitted by [`PlannerNoteModal`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlannerNoteEvent {
    /// User saved or canceled the modal.
    Close,
}

/// Reusable modal for editing a `BuildPlanner` note on a gem, item, or equipment slot.
pub struct PlannerNoteModal {
    session: Entity<SessionController>,
    target: PlannerNoteTarget,
    title: String,
    generated_text: Option<String>,
    input: Entity<TextArea>,
    _load_task: Option<Task<()>>,
}

impl EventEmitter<PlannerNoteEvent> for PlannerNoteModal {}

impl PlannerNoteModal {
    /// Creates the note editor modal for `target` with window title `title`.
    pub fn new(
        session: Entity<SessionController>,
        target: PlannerNoteTarget,
        title: impl Into<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| TextArea::new(window, cx).aria_label("Note").mono().rows(12));
        let target_query = target.clone();
        let query = session
            .read(cx)
            .query(move |session| session.build_planner_note(&target_query), cx);
        let load_task = cx.spawn(async move |this, cx| {
            let result: Result<PlannerNote, _> = query.await;
            let _ = this.update(cx, |modal, cx| {
                if let Ok(note) = result {
                    modal.generated_text = note.generated_text;
                    modal
                        .input
                        .update(cx, |area, cx| area.set_text(note.note, cx));
                    cx.notify();
                }
            });
        });
        Self {
            session,
            target,
            title: title.into(),
            generated_text: None,
            input,
            _load_task: Some(load_task),
        }
    }

    /// Underlying note [`TextArea`] entity.
    #[must_use]
    pub const fn input(&self) -> &Entity<TextArea> {
        &self.input
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let text = self.input.read(cx).text().to_string();
        let target = self.target.clone();
        self.session.update(cx, |session, cx| {
            session.set_build_planner_note(target, text, cx);
        });
        cx.emit(PlannerNoteEvent::Close);
    }
}

impl Render for PlannerNoteModal {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let modal_close = cx.entity().downgrade();
        let modal_cancel = cx.entity().downgrade();
        let modal_save = cx.entity().downgrade();
        let input = self.input.clone();
        let empty = self.input.read(cx).text().is_empty();

        let save =
            div()
                .debug_selector(|| "planner-note-save".to_owned())
                .child(Button::new("planner-note-save", "Save").primary().on_click(
                    move |_, _, cx| {
                        let _ = modal_save.update(cx, Self::save);
                    },
                ));
        let save = if empty {
            div()
                .id("planner-note-save-tip")
                .tooltip(|_, cx| {
                    cx.new(|_| TextTooltip("Save an empty note to remove it.".into()))
                        .into()
                })
                .child(save)
                .into_any_element()
        } else {
            save.into_any_element()
        };

        Modal::new("planner-note-modal", self.title.clone())
            .w(px(640.))
            .initial_focus(self.input.focus_handle(cx))
            .on_close(move |_, cx| {
                let _ = modal_close.update(cx, |_, cx| cx.emit(PlannerNoteEvent::Close));
            })
            .child(
                div()
                    .text_size(theme.text.small)
                    .text_color(theme.colors.text)
                    .child(
                        "Note shown on this entry in the exported .build (BuildPlanner) file.\n\
                         Leave blank to remove.",
                    ),
            )
            .child(
                div()
                    .text_size(theme.text.small)
                    .text_color(theme.colors.text_muted)
                    .child("Buttons below wrap the selected text in BuildPlanner markup."),
            )
            .child(render_font_markup_row(
                "planner-note-font",
                &self.input,
                theme,
            ))
            .child(render_color_markup_row(
                "planner-note-color",
                &self.input,
                theme,
            ))
            .when_some(self.generated_text.clone(), |modal, generated| {
                modal.child(
                    div()
                        .id("planner-note-add-item-text-tip")
                        .debug_selector(|| "planner-note-add-item-text".to_owned())
                        .tooltip(|_, cx| {
                            cx.new(|_| {
                                TextTooltip("Insert the generated item text at the caret".into())
                            })
                            .into()
                        })
                        .child(
                            Button::new("planner-note-add-item-text", "Add Item Text")
                                .compact()
                                .on_click(move |_, window, cx| {
                                    insert_text_at_selection(&input, &generated, window, cx);
                                }),
                        ),
                )
            })
            .child(self.input.clone())
            .footer(save)
            .footer(
                div()
                    .debug_selector(|| "planner-note-cancel".to_owned())
                    .child(Button::new("planner-note-cancel", "Cancel").on_click(
                        move |_, _, cx| {
                            let _ =
                                modal_cancel.update(cx, |_, cx| cx.emit(PlannerNoteEvent::Close));
                        },
                    )),
            )
    }
}
