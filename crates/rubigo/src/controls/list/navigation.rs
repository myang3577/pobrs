//! The keys of the list: the arrow, Home, End, and page keys move the selection over the rows that
//! are not disabled or headers, Enter activates the row, and typing finds a row by its label.

use std::time::Instant;

use gpui::{Context, KeyDownEvent, Window, px};

use super::{List, ListEvent, keys};

impl List {
    pub(super) fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        if let Some(next) = next_enabled_row(self.count, self.selected, delta, |ix| {
            self.row_is_disabled(ix, cx)
        }) {
            self.select_index(next, cx);
        }
    }

    fn page_size(&self) -> isize {
        let viewport = self
            .scroll_handle
            .0
            .borrow()
            .last_item_size
            .map_or(px(0.), |item| item.item.height);
        if viewport <= px(0.) || self.row_height <= px(0.) {
            return 10;
        }
        let rows = (viewport / self.row_height).floor().max(1.);
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Viewport height divided by row height fits in isize."
        )]
        let count = rows as isize;
        count
    }

    pub(super) fn on_select_prev(
        &mut self,
        _: &keys::SelectPrevious,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.type_ahead.clear();
        self.step(-1, cx);
    }

    pub(super) fn on_select_next(
        &mut self,
        _: &keys::SelectNext,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.type_ahead.clear();
        self.step(1, cx);
    }

    pub(super) fn on_select_first(
        &mut self,
        _: &keys::SelectFirst,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.type_ahead.clear();
        if let Some(first) = (0..self.count).find(|&ix| !self.row_is_disabled(ix, cx)) {
            self.select_index(first, cx);
        }
    }

    pub(super) fn on_select_last(
        &mut self,
        _: &keys::SelectLast,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.type_ahead.clear();
        if let Some(last) = (0..self.count)
            .rev()
            .find(|&ix| !self.row_is_disabled(ix, cx))
        {
            self.select_index(last, cx);
        }
    }

    pub(super) fn on_page_up(&mut self, _: &keys::PageUp, _: &mut Window, cx: &mut Context<Self>) {
        self.type_ahead.clear();
        let page = self.page_size();
        self.step(-page, cx);
    }

    pub(super) fn on_page_down(
        &mut self,
        _: &keys::PageDown,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.type_ahead.clear();
        let page = self.page_size();
        self.step(page, cx);
    }

    pub(super) fn on_activate(
        &mut self,
        _: &keys::Activate,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(ix) = self.selected
            && !self.row_is_disabled(ix, cx)
        {
            cx.emit(ListEvent::Activate(ix));
        }
    }

    pub(super) fn on_key_down(
        &mut self,
        event: &KeyDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mods = event.keystroke.modifiers;
        if self.disabled
            || mods.control
            || mods.platform
            || mods.alt
            || self.label_for_row.is_none()
        {
            return;
        }
        let Some(text) = event.keystroke.key_char.as_deref() else {
            return;
        };
        let is_disabled = self.is_row_disabled.as_ref();
        let is_header = self.is_header.as_ref();
        let Some(label_for_row) = self.label_for_row.as_ref() else {
            return;
        };
        let matched = self.type_ahead.push(
            text,
            Instant::now(),
            self.count,
            self.selected,
            |ix| {
                is_header.is_some_and(|check| check(ix, cx))
                    || is_disabled.is_some_and(|check| check(ix, cx))
            },
            |ix| label_for_row(ix, cx).to_string(),
        );
        if let Some(ix) = matched {
            cx.stop_propagation();
            self.select_index(ix, cx);
        }
    }
}

/// Find the next enabled row when moving by `delta` from `current`.
pub(in crate::controls) fn next_enabled_row(
    count: usize,
    current: Option<usize>,
    delta: isize,
    mut is_disabled: impl FnMut(usize) -> bool,
) -> Option<usize> {
    if count == 0 || delta == 0 {
        return None;
    }
    if delta > 0 {
        let start = match current {
            None => 0,
            Some(ix) => ix.saturating_add(delta.unsigned_abs()).min(count - 1),
        };
        (start..count)
            .find(|&ix| !is_disabled(ix))
            .or_else(|| (0..start).rev().find(|&ix| !is_disabled(ix)))
    } else {
        let start = match current {
            None => count - 1,
            Some(ix) => ix.saturating_sub(delta.unsigned_abs()),
        };
        (0..=start)
            .rev()
            .find(|&ix| !is_disabled(ix))
            .or_else(|| (start + 1..count).find(|&ix| !is_disabled(ix)))
    }
}

#[cfg(test)]
mod tests {
    use super::next_enabled_row;

    #[test]
    fn skips_disabled_rows_when_stepping() {
        let disabled = |ix: usize| ix == 1 || ix == 3;
        assert_eq!(next_enabled_row(5, None, 1, disabled), Some(0));
        assert_eq!(next_enabled_row(5, Some(0), 1, disabled), Some(2));
        assert_eq!(next_enabled_row(5, Some(2), 1, disabled), Some(4));
        assert_eq!(next_enabled_row(5, Some(4), 1, disabled), Some(4));
        assert_eq!(next_enabled_row(5, Some(4), -1, disabled), Some(2));
        assert_eq!(next_enabled_row(5, Some(2), -1, disabled), Some(0));
        assert_eq!(next_enabled_row(5, None, -1, disabled), Some(4));
    }

    #[test]
    fn returns_none_when_every_row_is_disabled() {
        assert_eq!(next_enabled_row(3, None, 1, |_| true), None);
        assert_eq!(next_enabled_row(0, None, 1, |_| false), None);
    }
}
