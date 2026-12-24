//! Multi-line text area with optional soft wrap, scrolling, undo grouping, IME, and color spans.

mod colors;
mod element;
mod geometry;
mod measure;
mod navigation;
mod render;
mod wrap;

use std::{borrow::Cow, ops::Range};

use gpui::{
    App, Context, EventEmitter, FocusHandle, Focusable, Font, Pixels, ScrollHandle, SharedString,
    Window, font, point, prelude::*, px,
};

use super::control::{TextControl, TextCore, attach_shared_handlers};
use super::ime::impl_text_input_handler;
use super::keys::AREA_CONTEXT;
use super::offsets::normalize_newlines;
use super::replace_text;
use crate::Theme;
use crate::controls::{FocusNext, FocusPrevious, handle_tab_focus};
use colors::{adjust_spans_for_edit, normalize_spans};
use geometry::PaintedArea;
use wrap::{CaretAffinity, WrapLayout};

pub use colors::ColorSpan;

/// A user action on a [`TextArea`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAreaEvent {
    /// The user changed the text.
    Change,
    /// The user pressed Enter in an area that submits on Enter.
    Submit,
    /// The user asked to undo in an area whose owner keeps the undo history.
    Undo,
    /// The user asked to redo in an area whose owner keeps the undo history.
    Redo,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum FontFamilyKind {
    #[default]
    Sans,
    Mono,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum TabBehavior {
    #[default]
    MoveFocus,
    InsertTab,
}

/// What Enter does.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum EnterKey {
    #[default]
    Newline,
    Submit,
}

/// Who keeps the undo history.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum UndoHistory {
    #[default]
    Area,
    Owner,
}

/// How the field is drawn.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum FieldLook {
    #[default]
    Boxed,
    /// As a [`super::TextInput`].
    Input,
    /// Only the text.
    Plain,
}

/// A multi-line text area with soft wrap, scrollbars, multi-step undo/redo, IME, and optional
/// per-run coloring.
///
/// Create it with `cx.new(|cx| TextArea::new(window, cx))` and place it inside a container with a
/// bounded height, or give it a fixed height with [`TextArea::rows`]. Only visible visual rows are
/// shaped and painted so large documents stay responsive. With soft wrap off, long lines scroll
/// horizontally.
pub struct TextArea {
    core: TextCore,
    scroll_handle: ScrollHandle,
    placeholder: SharedString,
    aria_label: SharedString,
    color_spans: Vec<ColorSpan>,
    font_kind: FontFamilyKind,
    text_size: Option<Pixels>,
    line_height: Option<f32>,
    tab_behavior: TabBehavior,
    soft_wrap: bool,
    enter_key: EnterKey,
    undo_history: UndoHistory,
    look: FieldLook,
    rows: Option<usize>,
    invalid: bool,
    affinity: CaretAffinity,
    goal_x: Option<Pixels>,
    scroll_to_caret: bool,
    wrap: Option<WrapLayout>,
    painted: Option<PaintedArea>,
}

impl EventEmitter<TextAreaEvent> for TextArea {}

impl TextControl for TextArea {
    fn core(&self) -> &TextCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut TextCore {
        &mut self.core
    }

    fn normalize_input<'a>(&self, text: &'a str, _: Range<usize>) -> Cow<'a, str> {
        normalize_newlines(text)
    }

    fn on_focus_gained(&mut self, _: &mut Window, _: &mut Context<Self>) {}

    fn take_history_step(&mut self, redo: bool, cx: &mut Context<Self>) -> bool {
        if self.undo_history == UndoHistory::Area {
            return false;
        }
        cx.emit(if redo {
            TextAreaEvent::Redo
        } else {
            TextAreaEvent::Undo
        });
        true
    }

    fn history_steps(&self) -> (bool, bool) {
        match self.undo_history {
            UndoHistory::Area => self.core.buffer.history_steps(),
            // The owner keeps the history, so the area cannot tell whether a step exists.
            UndoHistory::Owner => (true, true),
        }
    }

    fn on_selection_updated(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.affinity = CaretAffinity::Downstream;
        self.goal_x = None;
        self.scroll_to_caret = true;
    }

    fn on_text_updated(
        &mut self,
        (range, inserted_len): (Range<usize>, usize),
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        adjust_spans_for_edit(&mut self.color_spans, range.clone(), inserted_len);
        if let Some(wrap) = &mut self.wrap {
            let text_system = cx.text_system();
            wrap.apply_edit(
                self.core.buffer.text(),
                self.core.buffer.revision(),
                range,
                inserted_len,
                text_system,
            );
        }
        self.affinity = CaretAffinity::Downstream;
        self.goal_x = None;
        self.scroll_to_caret = true;
        cx.emit(TextAreaEvent::Change);
    }
}

impl_text_input_handler!(
    TextArea,
    TextArea::ime_bounds_for_range,
    TextArea::ime_character_index_for_point
);

impl TextArea {
    /// Create an empty, editable multi-line text area.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            core: TextCore::new(window, cx),
            scroll_handle: ScrollHandle::new(),
            placeholder: SharedString::default(),
            aria_label: SharedString::default(),
            color_spans: Vec::new(),
            font_kind: FontFamilyKind::Sans,
            text_size: None,
            line_height: None,
            tab_behavior: TabBehavior::MoveFocus,
            soft_wrap: true,
            enter_key: EnterKey::Newline,
            undo_history: UndoHistory::Area,
            look: FieldLook::Boxed,
            rows: None,
            invalid: false,
            affinity: CaretAffinity::Downstream,
            goal_x: None,
            scroll_to_caret: false,
            wrap: None,
            painted: None,
        }
    }

    /// Show muted placeholder text while the area is empty.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Set the accessible label announced for the text area.
    #[must_use]
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = label.into();
        self
    }

    /// Let the user select, scroll, and copy text, but not edit it.
    #[must_use]
    pub fn read_only(mut self) -> Self {
        self.core.access.read_only = true;
        self
    }

    /// Set whether Tab and Shift-Tab can move focus to the area. It is a Tab stop by default.
    #[must_use]
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.core.focus_handle = self.core.focus_handle.tab_stop(tab_stop);
        self
    }

    /// Choose whether pressing Tab inserts a `\t` character (`true`) or moves focus (`false`,
    /// the default). Shift-Tab always moves focus to the previous control.
    #[must_use]
    pub fn tab_inserts_tab(mut self, insert: bool) -> Self {
        self.tab_behavior = tab_behavior(insert);
        self
    }

    /// Set whether long lines wrap at the field width (`true`, the default) or scroll
    /// horizontally (`false`).
    #[must_use]
    pub fn soft_wrap(mut self, soft_wrap: bool) -> Self {
        self.soft_wrap = soft_wrap;
        self
    }

    /// Set whether Enter sends [`TextAreaEvent::Submit`] (`true`) or inserts a line break
    /// (`false`, the default). Shift-Enter always inserts a line break.
    #[must_use]
    pub fn submit_on_enter(mut self, submit: bool) -> Self {
        self.enter_key = if submit {
            EnterKey::Submit
        } else {
            EnterKey::Newline
        };
        self
    }

    /// Let the owner keep the undo history. Undo and Redo then send [`TextAreaEvent::Undo`] and
    /// [`TextAreaEvent::Redo`] and leave the text as it is; the owner restores it with
    /// [`TextArea::set_text`] and [`TextArea::set_selection`].
    #[must_use]
    pub fn external_undo(mut self, external: bool) -> Self {
        self.undo_history = if external {
            UndoHistory::Owner
        } else {
            UndoHistory::Area
        };
        self
    }

    /// Draw the area as a [`super::TextInput`] field: the padding of an input, and an
    /// outline that takes no space.
    #[must_use]
    pub fn like_input(mut self) -> Self {
        self.look = FieldLook::Input;
        self
    }

    /// Draw only the text, without a fill and an outline, for a page that frames the area.
    #[must_use]
    pub fn plain(mut self) -> Self {
        self.look = FieldLook::Plain;
        self
    }

    /// Set the line height as a multiple of the font size.
    #[must_use]
    pub fn line_height(mut self, multiplier: f32) -> Self {
        self.line_height = (multiplier.is_finite() && multiplier > 0.).then_some(multiplier);
        self
    }

    /// Fix the height to `rows` text rows. Without it, the area fills its container.
    #[must_use]
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = Some(rows);
        self
    }

    /// Render text in the theme monospace font.
    #[must_use]
    pub fn mono(mut self) -> Self {
        self.font_kind = FontFamilyKind::Mono;
        self
    }

    /// Override the font size used for this text area.
    #[must_use]
    pub fn text_size(mut self, size: Pixels) -> Self {
        self.text_size = Some(size);
        self
    }

    /// Set initial text before first render (normalizes CRLF/CR to LF and puts caret at end).
    #[must_use]
    pub fn text_content(mut self, text: impl Into<SharedString>) -> Self {
        let normalized = normalize_shared(text.into());
        let _ = self.core.buffer.set_text(normalized);
        self.color_spans = normalize_spans(
            self.core.buffer.text(),
            std::mem::take(&mut self.color_spans),
        );
        self
    }

    /// Set initial per-run foreground color spans.
    #[must_use]
    pub fn color_spans(mut self, spans: Vec<ColorSpan>) -> Self {
        self.color_spans = if self.core.buffer.text().is_empty() {
            spans
        } else {
            normalize_spans(self.core.buffer.text(), spans)
        };
        self
    }

    /// The current text.
    #[must_use]
    pub fn text(&self) -> &SharedString {
        self.core.buffer.text()
    }

    /// The selected UTF-8 byte range. Empty when only the caret shows.
    #[must_use]
    pub fn selection(&self) -> Range<usize> {
        self.core.buffer.selected_range.clone()
    }

    /// The current color spans, shifted by edits, undo, and redo since the caller set them.
    #[must_use]
    pub fn spans(&self) -> &[ColorSpan] {
        &self.color_spans
    }

    /// Whether the area shows the invalid state.
    #[must_use]
    pub fn is_invalid(&self) -> bool {
        self.invalid
    }

    /// Access the vertical scroll handle.
    #[must_use]
    pub fn scroll_handle(&self) -> &ScrollHandle {
        &self.scroll_handle
    }

    /// Replace the text, normalize CRLF/CR to LF, put the caret at its end, and clear undo
    /// history. Sends no event.
    pub fn set_text(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        if self.core.buffer.set_text(normalize_shared(text.into())) {
            self.color_spans = normalize_spans(
                self.core.buffer.text(),
                std::mem::take(&mut self.color_spans),
            );
            self.affinity = CaretAffinity::Downstream;
            self.goal_x = None;
            self.wrap = None;
            cx.notify();
        }
    }

    /// Replace the selection or caret position and scroll it into view.
    pub fn set_selection(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_area_range(range, CaretAffinity::Downstream, window, cx);
    }

    /// Update the accessible label announced for the text area.
    pub fn set_aria_label(&mut self, label: impl Into<SharedString>, cx: &mut Context<Self>) {
        replace_text(&mut self.aria_label, label.into(), cx);
    }

    /// Replace the per-run foreground color spans.
    pub fn set_color_spans(&mut self, spans: Vec<ColorSpan>, cx: &mut Context<Self>) {
        let next = normalize_spans(self.core.buffer.text(), spans);
        if self.color_spans != next {
            self.color_spans = next;
            cx.notify();
        }
    }

    /// Update whether long lines wrap at the field width or scroll horizontally.
    pub fn set_soft_wrap(&mut self, soft_wrap: bool, cx: &mut Context<Self>) {
        if self.soft_wrap != soft_wrap {
            self.soft_wrap = soft_wrap;
            self.wrap = None;
            self.painted = None;
            let offset = self.scroll_handle.offset();
            self.scroll_handle.set_offset(point(px(0.), offset.y));
            self.scroll_to_caret = true;
            cx.notify();
        }
    }

    /// Update the font size after creation.
    pub fn set_text_size(&mut self, size: Pixels, cx: &mut Context<Self>) {
        if self.text_size != Some(size) {
            self.text_size = Some(size);
            self.wrap = None;
            cx.notify();
        }
    }

    /// Set whether edits are blocked while keeping selection and scrolling enabled.
    pub fn set_read_only(&mut self, read_only: bool, cx: &mut Context<Self>) {
        if self.core.access.read_only != read_only {
            self.core.access.read_only = read_only;
            cx.notify();
        }
    }

    /// Set whether the area accepts input. A disabled area is not focusable. A read-only area
    /// stays read-only when enabled again.
    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        if self.core.access.disabled != disabled {
            self.core.access.disabled = disabled;
            self.core.focus_handle = self.core.focus_handle.clone().tab_stop(!disabled);
            cx.notify();
        }
    }

    /// Show the invalid state of the theme.
    pub fn set_invalid(&mut self, invalid: bool, cx: &mut Context<Self>) {
        if self.invalid != invalid {
            self.invalid = invalid;
            cx.notify();
        }
    }

    /// Update whether pressing Tab inserts `\t` or moves focus.
    pub fn set_tab_inserts_tab(&mut self, insert: bool, cx: &mut Context<Self>) {
        let next = tab_behavior(insert);
        if self.tab_behavior != next {
            self.tab_behavior = next;
            cx.notify();
        }
    }

    pub(super) fn resolved_font(&self, theme: &Theme) -> Font {
        let family = match self.font_kind {
            FontFamilyKind::Sans => theme.text.family.clone(),
            FontFamilyKind::Mono => theme.text.mono_family.clone(),
        };
        font(family)
    }

    pub(super) fn resolved_text_size(&self, theme: &Theme) -> Pixels {
        self.text_size.unwrap_or(theme.text.size)
    }

    pub(super) fn line_height_multiplier(&self, theme: &Theme) -> f32 {
        self.line_height.unwrap_or(theme.text.line_height)
    }

    pub(super) fn resolved_line_height(&self, theme: &Theme) -> Pixels {
        self.resolved_text_size(theme) * self.line_height_multiplier(theme)
    }

    /// The wrap width for a text column `width` wide, or `None` when soft wrap is off.
    pub(super) fn wrap_width_for(&self, width: Pixels) -> Option<Pixels> {
        self.soft_wrap.then_some(width)
    }

    pub(super) fn ensure_wrap(
        &mut self,
        font: &Font,
        font_size: Pixels,
        wrap_width: Option<Pixels>,
        cx: &App,
    ) {
        let rev = self.core.buffer.revision();
        let needs_rebuild = self
            .wrap
            .as_ref()
            .is_none_or(|wrap| !wrap.matches(rev, font, font_size, wrap_width));
        if needs_rebuild {
            let text_system = cx.text_system();
            self.wrap = Some(WrapLayout::build(
                self.core.buffer.text(),
                rev,
                font.clone(),
                font_size,
                wrap_width,
                text_system,
            ));
        }
    }

    pub(super) fn ensure_wrap_for_query(&mut self, cx: &App) {
        let theme = Theme::get(cx);
        let (font, font_size, wrap_width) = match &self.painted {
            Some(painted) => (painted.font.clone(), painted.font_size, painted.wrap_width),
            None => (
                self.resolved_font(theme),
                self.resolved_text_size(theme),
                self.wrap_width_for(px(0.)),
            ),
        };
        self.ensure_wrap(&font, font_size, wrap_width, cx);
    }

    fn attach_handlers(
        &self,
        container: gpui::Stateful<gpui::Div>,
        focused: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let editable = self.core.editable();
        let mut el = attach_shared_handlers(
            container
                .key_context(AREA_CONTEXT)
                .track_focus(&self.core.focus_handle),
            focused,
            editable,
            cx,
        );
        el = Self::attach_area_actions(el, editable, cx);
        if self.tab_behavior == TabBehavior::InsertTab && editable {
            el.on_action(cx.listener(|this, _: &FocusNext, window, cx| {
                this.insert_tab(window, cx);
            }))
            .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
        } else {
            handle_tab_focus(el)
        }
    }
}

fn tab_behavior(insert: bool) -> TabBehavior {
    if insert {
        TabBehavior::InsertTab
    } else {
        TabBehavior::MoveFocus
    }
}

fn normalize_shared(raw: SharedString) -> SharedString {
    match normalize_newlines(raw.as_ref()) {
        Cow::Borrowed(_) => raw,
        Cow::Owned(owned) => owned.into(),
    }
}

impl Focusable for TextArea {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.core.focus_handle.clone()
    }
}
