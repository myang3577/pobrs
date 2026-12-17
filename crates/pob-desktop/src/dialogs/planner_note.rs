//! Reusable `PoE` 2 `BuildPlanner` note editor modal for gems and equipment slots.

use gpui::{
    Context, Entity, EventEmitter, Focusable, IntoElement, ParentElement, Render, Styled, Task,
    Window, div, prelude::*, px,
};
use pob_app::{PlannerNote, PlannerNoteTarget};
use rubigo::{Button, Modal, TextArea, Theme};

use super::note_markup::{
    insert_text_at_selection, render_colour_markup_row, render_font_markup_row,
};
use crate::workbench::WorkbenchStore;

/// Events emitted by [`PlannerNoteModal`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlannerNoteEvent {
    /// User saved or cancelled the modal.
    Close,
}

/// Reusable modal for editing a `BuildPlanner` note on a gem or item slot.
pub struct PlannerNoteModal {
    store: Entity<WorkbenchStore>,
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
        store: Entity<WorkbenchStore>,
        target: PlannerNoteTarget,
        title: impl Into<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| TextArea::new(window, cx).aria_label("Note").mono().rows(12));
        let target_query = target.clone();
        let query = store
            .read(cx)
            .query(move |wb| wb.build_planner_note(&target_query), cx);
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
            store,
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
        self.store.update(cx, |store, cx| {
            store.set_build_planner_note(target, text, cx);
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

        Modal::new("planner-note-modal", self.title.clone())
            .w(px(640.))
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
            .child(render_colour_markup_row(
                "planner-note-color",
                &self.input,
                theme,
            ))
            .when_some(self.generated_text.clone(), |modal, generated| {
                modal.child(
                    div().child(
                        Button::new("planner-note-add-item-text", "Add Item Text")
                            .compact()
                            .on_click(move |_, window, cx| {
                                insert_text_at_selection(&input, &generated, window, cx);
                            }),
                    ),
                )
            })
            .child(self.input.clone())
            .footer(
                Button::new("planner-note-save", "Save").on_click(move |_, _, cx| {
                    let _ = modal_save.update(cx, Self::save);
                }),
            )
            .footer(
                Button::new("planner-note-cancel", "Cancel").on_click(move |_, _, cx| {
                    let _ = modal_cancel.update(cx, |_, cx| cx.emit(PlannerNoteEvent::Close));
                }),
            )
    }
}

/// The dialog closed, after a save or a cancel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlannerNoteClosed;

/// The note editor of one gem or item slot.
pub struct PlannerNoteDialog {
    store: Entity<WorkbenchStore>,
    target: PlannerNoteTarget,
    title: String,
    generated_text: Option<String>,
    input: Entity<TextArea>,
}

impl EventEmitter<PlannerNoteClosed> for PlannerNoteDialog {}

impl PlannerNoteDialog {
    /// The editor of `target`, titled `title`, with its current `note`.
    pub fn new(
        store: Entity<WorkbenchStore>,
        target: PlannerNoteTarget,
        title: impl Into<String>,
        note: PlannerNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| {
            let mut area = TextArea::new(window, cx).aria_label("Note").rows(12);
            area.set_text(note.note, cx);
            area
        });
        let focus = input.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        Self {
            store,
            target,
            title: title.into(),
            generated_text: note.generated_text,
            input,
        }
    }

    /// The text area of the note.
    #[must_use]
    pub const fn input(&self) -> &Entity<TextArea> {
        &self.input
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let note = self.input.read(cx).text().to_string();
        let target = self.target.clone();
        self.store.update(cx, |store, cx| {
            store.run_edit(move |wb| wb.set_build_planner_note(&target, note), cx);
        });
        cx.emit(PlannerNoteClosed);
    }

    fn insert_item_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(generated) = self.generated_text.clone() else {
            return;
        };
        insert_text_at_selection(&self.input, &generated, window, cx);
    }
}

impl Render for PlannerNoteDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let close = cx.entity().downgrade();
        let empty = self.input.read(cx).text().is_empty();
        let save = Button::new("planner-note-save", "Save")
            .on_click(cx.listener(|dialog, _, _, cx| dialog.save(cx)));
        let save = if empty {
            div()
                .id("planner-note-save-tip")
                .tooltip(|_, cx| {
                    cx.new(|_| {
                        crate::header::point_summary::TextTooltip(
                            "Save an empty note to remove it.".into(),
                        )
                    })
                    .into()
                })
                .child(save)
                .into_any_element()
        } else {
            save.into_any_element()
        };
        let add_text = self.generated_text.is_some().then(|| {
            Button::new("planner-note-item-text", "Add Item Text")
                .on_click(cx.listener(|dialog, _, window, cx| dialog.insert_item_text(window, cx)))
        });
        Modal::new("planner-note", self.title.clone())
            .w(px(640.))
            .on_close(move |_, cx| {
                let _ = close.update(cx, |_, cx| cx.emit(PlannerNoteClosed));
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(div().child(
                        "Note shown on this entry in the exported .build (BuildPlanner) file.",
                    ))
                    .child(div().child("Leave blank to remove."))
                    .child(
                        div()
                            .text_color(theme.colors.text_muted)
                            .child("Buttons below wrap the selected text in BuildPlanner markup."),
                    )
                    .child(render_font_markup_row(
                        "planner-note-font",
                        &self.input,
                        theme,
                    ))
                    .child(render_colour_markup_row(
                        "planner-note-color",
                        &self.input,
                        theme,
                    ))
                    .children(add_text)
                    .child(self.input.clone()),
            )
            .footer(save)
            .footer(
                Button::new("planner-note-cancel", "Cancel")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(PlannerNoteClosed))),
            )
    }
}

/// Reads the note of `target` and opens its editor in `slot` of `view`.
pub fn open_planner_note<V: 'static>(
    store: &Entity<WorkbenchStore>,
    target: PlannerNoteTarget,
    title: String,
    on_open: impl FnOnce(&mut V, Entity<PlannerNoteDialog>, &mut Window, &mut Context<V>) + 'static,
    window: &mut Window,
    cx: &mut Context<V>,
) {
    let read_target = target.clone();
    let query = store
        .read(cx)
        .query(move |wb| wb.build_planner_note(&read_target), cx);
    let store = store.clone();
    cx.spawn_in(window, async move |view, cx| {
        let Ok(note) = query.await else {
            return;
        };
        let _ = view.update_in(cx, |view, window, cx| {
            let dialog =
                cx.new(|cx| PlannerNoteDialog::new(store, target, title, note, window, cx));
            on_open(view, dialog, window, cx);
        });
    })
    .detach();
}
