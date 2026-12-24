//! The Notes tab: the notes of the build with upstream color codes, color buttons, an edit view
//! and a read view, zoom, and the undo history of the notes editor (upstream `NotesTab.lua`).

mod render;
mod toolbar;
mod zoom;

use gpui::{
    App, AppContext, Context, Entity, Focusable, Hsla, KeyBinding, Subscription, Window, actions,
    px, rgb,
};
use pob_session::BuildSession;
use pob_session::edit::notes::{
    NotesHistory, NotesText, apply_visible_edit, colored_parts, colored_text, find_edit,
    text_range, visible_index, visible_text,
};
use rubigo::{ColorSpan, TextArea, TextAreaEvent};

use crate::session::SessionController;
use crate::session::outbox::Outbox;
use zoom::{DEFAULT_SIZE, Zoom, zoomed};

/// Key context of the notes editor.
const NOTES_CONTEXT: &str = "NotesEditor";
/// Opacity of a shown color code.
const CODE_OPACITY: f32 = 0.55;

actions!(
    notes,
    [
        /// Make the notes text larger.
        ZoomIn,
        /// Make the notes text smaller.
        ZoomOut,
        /// Reset the notes text size.
        ZoomReset,
        /// Switch between the edit view and the read view of the notes.
        ToggleReadView,
        /// Show or hide the color codes in the notes.
        ToggleColorCodes,
    ]
);

/// Binds the zoom keys of the notes: Mod+= or Mod++, Mod+-, and Mod+0.
pub fn bind_keys(cx: &mut App) {
    let notes = Some(NOTES_CONTEXT);
    let [zoom_in, zoom_in_plus, zoom_out, zoom_reset] = if cfg!(target_os = "macos") {
        ["cmd-=", "cmd-+", "cmd--", "cmd-0"]
    } else {
        ["ctrl-=", "ctrl-+", "ctrl--", "ctrl-0"]
    };
    cx.bind_keys([
        KeyBinding::new(zoom_in, ZoomIn, notes),
        KeyBinding::new(zoom_in_plus, ZoomIn, notes),
        KeyBinding::new(zoom_out, ZoomOut, notes),
        KeyBinding::new(zoom_reset, ZoomReset, notes),
    ]);
}

fn color(rgb_value: u32, alpha: f32) -> Hsla {
    let mut color: Hsla = rgb(rgb_value).into();
    color.a = alpha;
    color
}

/// How the page shows the notes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NotesView {
    /// The text with the caret and the color buttons.
    #[default]
    Edit,
    /// The colored text only. The user can select and copy it.
    Read,
}

/// The Notes tab. Each change becomes part of the build at once.
pub struct NotesTab {
    session: Entity<SessionController>,
    area: Entity<TextArea>,
    /// The notes with their color codes.
    text: String,
    view: NotesView,
    /// Whether the edit view shows the color codes.
    show_codes: bool,
    history: NotesHistory,
    outbox: Outbox<String>,
    size: f32,
    generation: Option<u64>,
    _subscriptions: Vec<Subscription>,
}

impl NotesTab {
    /// Creates the tab for the build of `session`.
    pub fn new(
        session: Entity<SessionController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let area = cx.new(|cx| {
            TextArea::new(window, cx)
                .aria_label("Build notes")
                .plain()
                .placeholder("Write your plans, your gear list, or reminders for this build here.")
                .external_undo(true)
                .text_size(px(DEFAULT_SIZE))
                .line_height(1.4)
        });
        let subscriptions = vec![
            cx.observe(&session, |this, _, cx| this.sync(cx)),
            cx.subscribe_in(&area, window, |this, area, event, window, cx| {
                this.on_area_event(area, *event, window, cx);
            }),
        ];
        let mut tab = Self {
            session,
            area,
            text: String::new(),
            view: NotesView::Edit,
            show_codes: false,
            history: NotesHistory::new(""),
            outbox: Outbox::default(),
            size: DEFAULT_SIZE,
            generation: None,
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

    /// The notes with their color codes, as the tab has them.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whether the text area shows the color codes.
    #[must_use]
    pub const fn shows_codes(&self) -> bool {
        self.show_codes && matches!(self.view, NotesView::Edit)
    }

    /// The view that shows the notes.
    #[must_use]
    pub const fn view(&self) -> NotesView {
        self.view
    }

    /// The text height in pixels.
    #[must_use]
    pub const fn text_size(&self) -> f32 {
        self.size
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        let (generation, notes) = {
            let session = self.session.read(cx);
            (
                session.build_generation(),
                session.build().map(|build| build.notes.clone()),
            )
        };
        let Some(notes) = notes else {
            return;
        };
        if self.generation != Some(generation) {
            // A new build starts a fresh editor, as upstream: the edit view, codes hidden,
            // and the default size.
            self.generation = Some(generation);
            self.outbox.clear();
            self.view = NotesView::Edit;
            self.show_codes = false;
            self.size = DEFAULT_SIZE;
            self.area.update(cx, |area, cx| {
                area.set_read_only(false, cx);
                area.set_text_size(px(DEFAULT_SIZE), cx);
            });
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

    /// The text that the text area has: with the color codes, or without them.
    fn shown_text(&self) -> String {
        if self.shows_codes() {
            self.text.clone()
        } else {
            visible_text(&self.text)
        }
    }

    /// The color spans of the shown text.
    fn spans(&self) -> Vec<ColorSpan> {
        let mut at = 0;
        colored_parts(&self.text)
            .into_iter()
            .filter(|part| self.shows_codes() || !part.is_code)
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
        let at = if self.shows_codes() {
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
        self.outbox.send(
            self.text.clone(),
            &self.session,
            BuildSession::update_notes,
            cx,
        );
    }

    fn on_area_event(
        &mut self,
        area: &Entity<TextArea>,
        event: TextAreaEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The text control sends Undo and Redo also while it is read-only.
        if self.view == NotesView::Read {
            return;
        }
        match event {
            TextAreaEvent::Change => {
                let (shown, caret) = {
                    let area = area.read(cx);
                    (area.text().to_string(), area.selection().end)
                };
                let state = if self.shows_codes() {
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

    /// Colors the selected text, or puts the code at the caret, like upstream `SetColor`.
    pub fn color_selection(&mut self, code: &str, window: &mut Window, cx: &mut Context<Self>) {
        let selection = self.area.read(cx).selection();
        let range = if self.shows_codes() {
            selection
        } else {
            text_range(&self.text, selection.start, selection.end)
        };
        let state = colored_text(&self.text, range, code);
        self.change(&state, window, cx);
        let handle = self.area.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
    }

    /// The caret in the text with codes.
    fn caret(&self, cx: &App) -> usize {
        let caret = self.area.read(cx).selection().end;
        if self.shows_codes() {
            caret
        } else {
            text_range(&self.text, caret, caret).end
        }
    }

    /// Shows or hides the color codes of the edit view.
    pub fn toggle_codes(
        &mut self,
        _: &ToggleColorCodes,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.view == NotesView::Read {
            return;
        }
        let caret = self.caret(cx);
        self.show_codes = !self.show_codes;
        self.show_text(caret, Some(window), cx);
        cx.notify();
    }

    /// Changes to the other view.
    pub fn toggle_view(&mut self, _: &ToggleReadView, window: &mut Window, cx: &mut Context<Self>) {
        self.set_view(
            match self.view {
                NotesView::Edit => NotesView::Read,
                NotesView::Read => NotesView::Edit,
            },
            window,
            cx,
        );
    }

    /// Shows the notes in `view` and gives them the focus.
    fn set_view(&mut self, view: NotesView, window: &mut Window, cx: &mut Context<Self>) {
        let caret = self.caret(cx);
        self.view = view;
        self.area.update(cx, |area, cx| {
            area.set_read_only(view == NotesView::Read, cx);
        });
        self.show_text(caret, Some(window), cx);
        let handle = self.area.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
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
