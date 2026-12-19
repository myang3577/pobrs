//! Shared text storage, selection, IME mark, access flags, and undo history.

use std::{ops::Range, time::Instant};

use gpui::SharedString;

use super::history::{EditKind, EditRecord, History, HistoryPatch};
use super::offsets::{clamp_char_boundary, offset_from_utf16, offset_to_utf16};

/// What the user can do with a text control. The two flags are independent, so enabling a
/// read-only control keeps it read-only.
#[derive(Clone, Copy, Default)]
pub(super) struct Access {
    pub(super) read_only: bool,
    pub(super) disabled: bool,
}

impl Access {
    pub(super) fn editable(self) -> bool {
        !self.read_only && !self.disabled
    }
}

/// Shared text storage, selection, IME marked range, and undo/redo history.
#[derive(Default)]
pub(super) struct TextBuffer {
    text: SharedString,
    revision: u64,
    pub(super) selected_range: Range<usize>,
    pub(super) selection_reversed: bool,
    pub(super) marked_range: Option<Range<usize>>,
    history: History,
}

impl TextBuffer {
    pub(super) fn text(&self) -> &SharedString {
        &self.text
    }

    pub(super) fn revision(&self) -> u64 {
        self.revision
    }

    pub(super) fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    /// Replace all text, put the caret at its end, and clear history. Returns whether text changed.
    pub(super) fn set_text(&mut self, text: SharedString) -> bool {
        if text == self.text {
            return false;
        }
        let end = text.len();
        self.text = text;
        self.revision = self.revision.wrapping_add(1);
        self.selected_range = end..end;
        self.selection_reversed = false;
        self.marked_range = None;
        self.history.clear();
        true
    }

    pub(super) fn select_range(&mut self, range: Range<usize>) {
        let start = clamp_char_boundary(&self.text, range.start);
        let end = clamp_char_boundary(&self.text, range.end);
        self.selected_range = start.min(end)..start.max(end);
        self.selection_reversed = false;
        self.history.break_group();
    }

    pub(super) fn select_to(&mut self, offset: usize) {
        let offset = clamp_char_boundary(&self.text, offset);
        if self.selection_reversed {
            self.selected_range.start = offset;
        } else {
            self.selected_range.end = offset;
        }
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        self.history.break_group();
    }

    pub(super) fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        offset_from_utf16(&self.text, range.start)..offset_from_utf16(&self.text, range.end)
    }

    pub(super) fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        offset_to_utf16(&self.text, range.start)..offset_to_utf16(&self.text, range.end)
    }

    /// The byte range that platform input replaces: explicit range, marked text, or selection.
    pub(super) fn input_range(&self, range_utf16: Option<&Range<usize>>) -> Range<usize> {
        range_utf16
            .map(|range| self.range_from_utf16(range))
            .or_else(|| self.marked_range.clone())
            .unwrap_or_else(|| self.selected_range.clone())
    }

    /// Replace `range` with `new_text`, move the caret after it, and record undo history.
    pub(super) fn edit(
        &mut self,
        range: Range<usize>,
        new_text: &str,
        kind: EditKind,
        at: Instant,
    ) -> Range<usize> {
        let start = clamp_char_boundary(&self.text, range.start);
        let end = clamp_char_boundary(&self.text, range.end);
        let range = start.min(end)..start.max(end);
        let caret = range.start + new_text.len();

        let before_selection = self.selected_range.clone();
        let before_reversed = self.selection_reversed;
        let removed = &self.text[range.clone()];
        self.history.record(EditRecord {
            start: range.start,
            removed,
            inserted: new_text,
            before_selection,
            before_reversed,
            after_selection: caret..caret,
            after_reversed: false,
            kind,
            at,
        });

        self.apply_replacement(range.clone(), new_text);
        self.selected_range = caret..caret;
        self.selection_reversed = false;
        self.marked_range = None;
        range
    }

    /// Whether an undo step and a redo step exist.
    pub(super) fn history_steps(&self) -> (bool, bool) {
        self.history.steps()
    }

    /// Apply the top undo step if available. Returns the replaced range and the inserted length.
    pub(super) fn undo(&mut self) -> Option<(Range<usize>, usize)> {
        let patch = self.history.undo()?;
        Some(self.apply_patch(patch))
    }

    /// Apply the top redo step if available. Returns the replaced range and the inserted length.
    pub(super) fn redo(&mut self) -> Option<(Range<usize>, usize)> {
        let patch = self.history.redo()?;
        Some(self.apply_patch(patch))
    }

    fn apply_patch(&mut self, patch: HistoryPatch) -> (Range<usize>, usize) {
        self.apply_replacement(patch.range.clone(), &patch.replacement);
        self.selected_range = patch.selection;
        self.selection_reversed = patch.selection_reversed;
        self.marked_range = None;
        (patch.range, patch.replacement.len())
    }

    fn apply_replacement(&mut self, range: Range<usize>, new_text: &str) {
        let mut next = String::with_capacity(self.text.len() - range.len() + new_text.len());
        next.push_str(&self.text[..range.start]);
        next.push_str(new_text);
        next.push_str(&self.text[range.end..]);
        self.text = next.into();
        self.revision = self.revision.wrapping_add(1);
    }
}
