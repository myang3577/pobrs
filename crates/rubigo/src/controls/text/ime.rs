//! Shared [`gpui::EntityInputHandler`] delegates for [`super::control::TextControl`]s.

use std::ops::Range;

use gpui::{Context, UTF16Selection, Window};

use super::control::{TextControl, edit, select_range};
use super::history::EditKind;
use super::offsets::offset_to_utf16;

pub(super) fn text_for_range<T: TextControl>(
    this: &T,
    range_utf16: &Range<usize>,
    actual_range: &mut Option<Range<usize>>,
) -> String {
    let range = this.core().buffer.range_from_utf16(range_utf16);
    actual_range.replace(this.core().buffer.range_to_utf16(&range));
    this.core().buffer.text()[range].to_owned()
}

pub(super) fn selected_text_range<T: TextControl>(this: &T) -> UTF16Selection {
    let buffer = &this.core().buffer;
    UTF16Selection {
        range: buffer.range_to_utf16(&buffer.selected_range),
        reversed: buffer.selection_reversed,
    }
}

pub(super) fn set_selected_text_range<T: TextControl>(
    this: &mut T,
    range_utf16: &Range<usize>,
    window: &mut Window,
    cx: &mut Context<T>,
) {
    let range = this.core().buffer.range_from_utf16(range_utf16);
    select_range(this, range, window, cx);
}

pub(super) fn text_length_utf16<T: TextControl>(this: &T) -> usize {
    this.core().buffer.text().encode_utf16().count()
}

pub(super) fn marked_text_range<T: TextControl>(this: &T) -> Option<Range<usize>> {
    let buffer = &this.core().buffer;
    buffer
        .marked_range
        .as_ref()
        .map(|range| buffer.range_to_utf16(range))
}

pub(super) fn unmark_text<T: TextControl>(this: &mut T, window: &mut Window, cx: &mut Context<T>) {
    this.core_mut().buffer.marked_range = None;
    window.notify_text_input_changed(&this.core().focus_handle);
    cx.notify();
}

pub(super) fn replace_text<T: TextControl>(
    this: &mut T,
    range_utf16: Option<&Range<usize>>,
    new_text: &str,
    window: &mut Window,
    cx: &mut Context<T>,
) {
    if let Some((range, normalized)) = prepare_edit(this, range_utf16, new_text) {
        let kind = if normalized.contains('\n') {
            EditKind::Other
        } else {
            EditKind::Typing
        };
        edit(this, range, &normalized, kind, window, cx);
    }
}

pub(super) fn replace_and_mark_text<T: TextControl>(
    this: &mut T,
    range_utf16: Option<&Range<usize>>,
    new_text: &str,
    new_selected_range_utf16: Option<&Range<usize>>,
    window: &mut Window,
    cx: &mut Context<T>,
) {
    let Some((range, normalized)) = prepare_edit(this, range_utf16, new_text) else {
        return;
    };
    edit(
        this,
        range.clone(),
        &normalized,
        EditKind::Typing,
        window,
        cx,
    );
    if !normalized.is_empty() {
        this.core_mut().buffer.marked_range = Some(range.start..range.start + normalized.len());
    }
    if let Some(selected) = new_selected_range_utf16 {
        let start = offset_to_utf16(this.core().buffer.text(), range.start);
        let inserted = normalized.encode_utf16().count();
        let next_sel = this.core().buffer.range_from_utf16(
            &(start + selected.start.min(inserted)..start + selected.end.min(inserted)),
        );
        this.core_mut().buffer.selected_range = next_sel;
    }
}

fn prepare_edit<T: TextControl>(
    this: &T,
    range_utf16: Option<&Range<usize>>,
    new_text: &str,
) -> Option<(Range<usize>, String)> {
    if !this.core().editable() {
        return None;
    }
    let range = this.core().buffer.input_range(range_utf16);
    let normalized = this.normalize_input(new_text, range.clone()).into_owned();
    Some((range, normalized))
}

/// Implement [`gpui::EntityInputHandler`] for a [`TextControl`], delegating the 8 shared methods
/// and calling `bounds_fn` and `point_fn` for geometry-specific queries.
macro_rules! impl_text_input_handler {
    ($ty:ty, $bounds_fn:path, $point_fn:path) => {
        impl gpui::EntityInputHandler for $ty {
            fn text_for_range(
                &mut self,
                range_utf16: std::ops::Range<usize>,
                actual_range: &mut Option<std::ops::Range<usize>>,
                _: &mut gpui::Window,
                _: &mut gpui::Context<Self>,
            ) -> Option<String> {
                Some($crate::controls::text::ime::text_for_range(
                    self,
                    &range_utf16,
                    actual_range,
                ))
            }

            fn selected_text_range(
                &mut self,
                _: bool,
                _: &mut gpui::Window,
                _: &mut gpui::Context<Self>,
            ) -> Option<gpui::UTF16Selection> {
                Some($crate::controls::text::ime::selected_text_range(self))
            }

            fn set_selected_text_range(
                &mut self,
                range_utf16: std::ops::Range<usize>,
                window: &mut gpui::Window,
                cx: &mut gpui::Context<Self>,
            ) {
                $crate::controls::text::ime::set_selected_text_range(
                    self,
                    &range_utf16,
                    window,
                    cx,
                );
            }

            fn text_length_utf16(
                &mut self,
                _: &mut gpui::Window,
                _: &mut gpui::Context<Self>,
            ) -> Option<usize> {
                Some($crate::controls::text::ime::text_length_utf16(self))
            }

            fn marked_text_range(
                &self,
                _: &mut gpui::Window,
                _: &mut gpui::Context<Self>,
            ) -> Option<std::ops::Range<usize>> {
                $crate::controls::text::ime::marked_text_range(self)
            }

            fn unmark_text(&mut self, window: &mut gpui::Window, cx: &mut gpui::Context<Self>) {
                $crate::controls::text::ime::unmark_text(self, window, cx);
            }

            fn replace_text_in_range(
                &mut self,
                range_utf16: Option<std::ops::Range<usize>>,
                new_text: &str,
                window: &mut gpui::Window,
                cx: &mut gpui::Context<Self>,
            ) {
                $crate::controls::text::ime::replace_text(
                    self,
                    range_utf16.as_ref(),
                    new_text,
                    window,
                    cx,
                );
            }

            fn replace_and_mark_text_in_range(
                &mut self,
                range_utf16: Option<std::ops::Range<usize>>,
                new_text: &str,
                new_selected_range_utf16: Option<std::ops::Range<usize>>,
                window: &mut gpui::Window,
                cx: &mut gpui::Context<Self>,
            ) {
                $crate::controls::text::ime::replace_and_mark_text(
                    self,
                    range_utf16.as_ref(),
                    new_text,
                    new_selected_range_utf16.as_ref(),
                    window,
                    cx,
                );
            }

            fn bounds_for_range(
                &mut self,
                range_utf16: std::ops::Range<usize>,
                bounds: gpui::Bounds<gpui::Pixels>,
                window: &mut gpui::Window,
                cx: &mut gpui::Context<Self>,
            ) -> Option<gpui::Bounds<gpui::Pixels>> {
                let bounds = $bounds_fn(self, range_utf16, bounds, window, cx)?;
                Some($crate::zoom::to_window(bounds, cx))
            }

            fn character_index_for_point(
                &mut self,
                point: gpui::Point<gpui::Pixels>,
                window: &mut gpui::Window,
                cx: &mut gpui::Context<Self>,
            ) -> Option<usize> {
                let point = $crate::zoom::from_window(point, cx);
                $point_fn(self, point, window, cx)
            }
        }
    };
}

pub(super) use impl_text_input_handler;
