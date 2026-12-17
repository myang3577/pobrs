//! The Notes tab: the notes of the build with upstream colour codes, colour buttons, zoom, and
//! the undo history of the notes editor (upstream `NotesTab.lua`).

mod live;
mod render;
mod zoom;

use gpui::{
    App, AppContext, Context, Entity, Focusable, Hsla, KeyBinding, Subscription, Window, actions,
    px, rgb,
};
use pob_app::AppError;
use pob_workbench::edit::notes::{
    NotesHistory, NotesText, apply_visible_edit, colored_parts, colored_text, find_edit,
    text_range, visible_index, visible_text,
};
use rubigo::{ColorSpan, TextArea, TextAreaEvent};

use crate::workbench::WorkbenchStore;
use live::NotesOutbox;
use zoom::{DEFAULT_SIZE, Zoom, zoomed};

/// Key context of the notes editor.
const NOTES_CONTEXT: &str = "NotesEditor";
/// Opacity of a shown colour code.
const CODE_OPACITY: f32 = 0.55;

actions!(
    notes,
    [
        /// Undo the last change of the notes.
        NotesUndo,
        /// Redo the last undone change of the notes.
        NotesRedo,
        /// Make the notes text larger.
        ZoomIn,
        /// Make the notes text smaller.
        ZoomOut,
        /// Reset the notes text size.
        ZoomReset,
    ]
);

/// Binds the zoom keys of the notes, and the history keys that the text area does not have.
pub fn bind_keys(cx: &mut App) {
    let notes = Some(NOTES_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("ctrl-=", ZoomIn, notes),
        KeyBinding::new("ctrl-+", ZoomIn, notes),
        KeyBinding::new("ctrl--", ZoomOut, notes),
        KeyBinding::new("ctrl-0", ZoomReset, notes),
    ]);
    if cfg!(target_os = "macos") {
        cx.bind_keys([
            KeyBinding::new("cmd-=", ZoomIn, notes),
            KeyBinding::new("cmd-+", ZoomIn, notes),
            KeyBinding::new("cmd--", ZoomOut, notes),
            KeyBinding::new("cmd-0", ZoomReset, notes),
            KeyBinding::new("ctrl-z", NotesUndo, notes),
            KeyBinding::new("ctrl-shift-z", NotesRedo, notes),
            KeyBinding::new("ctrl-y", NotesRedo, notes),
        ]);
    }
}

fn color(rgb_value: u32, alpha: f32) -> Hsla {
    let mut color: Hsla = rgb(rgb_value).into();
    color.a = alpha;
    color
}

/// The Notes tab. Each change becomes part of the build at once.
pub struct NotesTab {
    store: Entity<WorkbenchStore>,
    area: Entity<TextArea>,
    /// The notes with their colour codes.
    text: String,
    show_codes: bool,
    history: NotesHistory,
    outbox: NotesOutbox,
    size: f32,
    generation: Option<u64>,
    focus_requested: bool,
    _subscriptions: Vec<Subscription>,
}

impl NotesTab {
    /// Creates the tab for the build of `store`.
    pub fn new(store: Entity<WorkbenchStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let area = cx.new(|cx| {
            TextArea::new(window, cx)
                .aria_label("Build notes")
                .soft_wrap(false)
                .external_undo(true)
                .text_size(px(DEFAULT_SIZE))
                .line_height(1.4)
        });
        let subscriptions = vec![
            cx.observe(&store, |this, _, cx| this.sync(cx)),
            cx.subscribe_in(&area, window, |this, area, event, window, cx| {
                this.on_area_event(area, *event, window, cx);
            }),
        ];
        let mut tab = Self {
            store,
            area,
            text: String::new(),
            show_codes: false,
            history: NotesHistory::new(""),
            outbox: NotesOutbox::default(),
            size: DEFAULT_SIZE,
            generation: None,
            focus_requested: false,
            _subscriptions: subscriptions,
        };
        tab.sync(cx);
        tab
    }

    /// The text area of the notes.
    #[must_use]
    pub const fn area(&self) -> &Entity<TextArea> {
        &self.area
    }

    /// The notes with their colour codes, as the tab has them.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whether the text area shows the colour codes.
    #[must_use]
    pub const fn shows_codes(&self) -> bool {
        self.show_codes
    }

    /// The text height in pixels.
    #[must_use]
    pub const fn text_size(&self) -> f32 {
        self.size
    }

    /// Puts the focus in the notes at the next frame, as upstream does when the tab opens.
    pub fn request_focus(&mut self, cx: &mut Context<Self>) {
        self.focus_requested = true;
        cx.notify();
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        let (generation, notes) = {
            let store = self.store.read(cx);
            (
                store.build_generation(),
                store.build().map(|build| build.notes.clone()),
            )
        };
        let Some(notes) = notes else {
            return;
        };
        if self.generation != Some(generation) {
            // A new build starts a fresh editor, as upstream: codes hidden and the default size.
            self.generation = Some(generation);
            self.outbox.clear();
            self.show_codes = false;
            self.size = DEFAULT_SIZE;
            self.area
                .update(cx, |area, cx| area.set_text_size(px(DEFAULT_SIZE), cx));
            self.history = NotesHistory::new(&notes);
            self.text = notes;
            self.show_text(self.text.len(), None, cx);
        } else if !self.outbox.is_pending() && notes != self.text {
            // A change from outside the editor, such as an undo of the build.
            self.history.follow(&notes);
            self.text = notes;
            self.show_text(self.text.len(), None, cx);
        }
        cx.notify();
    }

    /// The text that the text area has: with the colour codes, or without them.
    fn shown_text(&self) -> String {
        if self.show_codes {
            self.text.clone()
        } else {
            visible_text(&self.text)
        }
    }

    /// The colour spans of the shown text.
    fn spans(&self) -> Vec<ColorSpan> {
        let mut at = 0;
        colored_parts(&self.text)
            .into_iter()
            .filter(|part| self.show_codes || !part.is_code)
            .map(|part| {
                let len = part.range.len();
                let alpha = if part.is_code { CODE_OPACITY } else { 1. };
                let span = ColorSpan::new(at..at + len, color(part.color, alpha));
                at += len;
                span
            })
            .collect()
    }

    /// Shows the notes with the caret at `caret` of the text with codes. With `window`, the
    /// caret moves at once; without, it moves to the end of the text.
    fn show_text(&self, caret: usize, window: Option<&mut Window>, cx: &mut Context<Self>) {
        let shown = self.shown_text();
        let at = if self.show_codes {
            caret
        } else {
            visible_index(&self.text, caret)
        };
        let spans = self.spans();
        self.area.update(cx, |area, cx| {
            if area.text().as_ref() != shown {
                area.set_text(shown, cx);
            }
            area.set_color_spans(spans, cx);
            if let Some(window) = window
                && area.selection() != (at..at)
            {
                area.set_selection(at..at, window, cx);
            }
        });
    }

    /// Makes `state` the current notes and sends it to the build.
    fn apply(&mut self, state: &NotesText, window: &mut Window, cx: &mut Context<Self>) {
        self.text.clone_from(&state.text);
        self.send(cx);
        self.show_text(state.caret, Some(window), cx);
        cx.notify();
    }

    fn change(&mut self, state: &NotesText, window: &mut Window, cx: &mut Context<Self>) {
        self.history.record(state.clone());
        self.apply(state, window, cx);
    }

    fn send(&self, cx: &mut Context<Self>) {
        if !self.outbox.put(self.text.clone()) {
            return;
        }
        let outbox = self.outbox.clone();
        self.store.update(cx, |store, cx| {
            store.run_edit(
                move |workbench| {
                    let sent = match outbox.take() {
                        Some(text) => workbench.update_notes(text),
                        None => workbench
                            .build_view()?
                            .ok_or_else(|| AppError::NoActiveBuild.into()),
                    };
                    outbox.finish();
                    sent
                },
                cx,
            );
        });
    }

    fn on_area_event(
        &mut self,
        area: &Entity<TextArea>,
        event: TextAreaEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            TextAreaEvent::Change => {
                let (shown, caret) = {
                    let area = area.read(cx);
                    (area.text().to_string(), area.selection().end)
                };
                let state = if self.show_codes {
                    NotesText { text: shown, caret }
                } else {
                    let edit = find_edit(&visible_text(&self.text), &shown, caret);
                    apply_visible_edit(&self.text, &edit)
                };
                self.change(&state, window, cx);
            }
            TextAreaEvent::Undo => self.step_history(false, window, cx),
            TextAreaEvent::Redo => self.step_history(true, window, cx),
            TextAreaEvent::Submit => {}
        }
    }

    fn step_history(&mut self, redo: bool, window: &mut Window, cx: &mut Context<Self>) {
        let state = if redo {
            self.history.redo()
        } else {
            self.history.undo()
        };
        if let Some(state) = state.cloned() {
            self.apply(&state, window, cx);
        }
    }

    /// Colours the selected text, or puts the code at the caret, like upstream `SetColor`.
    pub fn color_selection(&mut self, code: &str, window: &mut Window, cx: &mut Context<Self>) {
        let selection = self.area.read(cx).selection();
        let range = if self.show_codes {
            selection
        } else {
            text_range(&self.text, selection.start, selection.end)
        };
        let state = colored_text(&self.text, range, code);
        self.change(&state, window, cx);
        let handle = self.area.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
    }

    /// Shows or hides the colour codes.
    pub fn toggle_codes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let selection = self.area.read(cx).selection();
        let caret = if self.show_codes {
            selection.end
        } else {
            text_range(&self.text, selection.end, selection.end).end
        };
        self.show_codes = !self.show_codes;
        self.show_text(caret, Some(window), cx);
        cx.notify();
    }

    fn zoom(&mut self, zoom: Zoom, cx: &mut Context<Self>) {
        self.size = zoomed(self.size, zoom);
        let size = px(self.size);
        self.area
            .update(cx, |area, cx| area.set_text_size(size, cx));
        cx.notify();
    }
}
