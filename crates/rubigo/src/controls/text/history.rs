//! Bounded delta undo/redo history with time- and kind-based grouping.

use std::{
    collections::VecDeque,
    ops::Range,
    time::{Duration, Instant},
};

/// Maximum number of undo steps retained.
const MAX_HISTORY: usize = 200;

/// Consecutive edits of the same kind within this window merge into one undo step.
pub(super) const UNDO_GROUP_TIMEOUT: Duration = Duration::from_secs(1);

/// Classification of an edit used to decide whether adjacent edits coalesce.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EditKind {
    /// Typed or composed text (without line breaks).
    Typing,
    /// Backspace or forward delete.
    Deleting,
    /// Paste, cut, newline, or any edit that always forms its own undo step.
    Other,
}

/// One reversible text edit and the selection before and after it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    start: usize,
    removed: String,
    inserted: String,
    before_selection: Range<usize>,
    before_reversed: bool,
    after_selection: Range<usize>,
    after_reversed: bool,
}

/// A delta to apply to the text buffer when undoing or redoing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct HistoryPatch {
    pub(super) range: Range<usize>,
    pub(super) replacement: String,
    pub(super) selection: Range<usize>,
    pub(super) selection_reversed: bool,
}

/// Parameters describing one recorded edit.
pub(super) struct EditRecord<'a> {
    pub(super) start: usize,
    pub(super) removed: &'a str,
    pub(super) inserted: &'a str,
    pub(super) before_selection: Range<usize>,
    pub(super) before_reversed: bool,
    pub(super) after_selection: Range<usize>,
    pub(super) after_reversed: bool,
    pub(super) kind: EditKind,
    pub(super) at: Instant,
}

#[derive(Clone, Copy)]
struct LastGroup {
    kind: EditKind,
    at: Instant,
}

/// Multi-step undo and redo stack with edit coalescing.
#[derive(Default)]
pub(super) struct History {
    undo: VecDeque<Entry>,
    redo: Vec<Entry>,
    last: Option<LastGroup>,
}

impl History {
    /// End the active coalescing group so the next edit starts a new undo step.
    pub(super) fn break_group(&mut self) {
        self.last = None;
    }

    /// Whether an undo step and a redo step exist.
    pub(super) fn steps(&self) -> (bool, bool) {
        (!self.undo.is_empty(), !self.redo.is_empty())
    }

    /// Clear all undo and redo entries.
    pub(super) fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.last = None;
    }

    /// Record an edit, coalescing into the top undo entry when contiguous and within the group
    /// timeout.
    pub(super) fn record(&mut self, edit: EditRecord<'_>) {
        self.redo.clear();
        let can_group = edit.kind != EditKind::Other
            && self.last.is_some_and(|last| {
                last.kind == edit.kind
                    && edit.at.saturating_duration_since(last.at) < UNDO_GROUP_TIMEOUT
            });

        if can_group && self.try_coalesce(&edit) {
            self.last = Some(LastGroup {
                kind: edit.kind,
                at: edit.at,
            });
            return;
        }

        if self.undo.len() == MAX_HISTORY {
            self.undo.pop_front();
        }
        self.undo.push_back(Entry {
            start: edit.start,
            removed: edit.removed.to_owned(),
            inserted: edit.inserted.to_owned(),
            before_selection: edit.before_selection,
            before_reversed: edit.before_reversed,
            after_selection: edit.after_selection,
            after_reversed: edit.after_reversed,
        });
        self.last = (edit.kind != EditKind::Other).then_some(LastGroup {
            kind: edit.kind,
            at: edit.at,
        });
    }

    /// Pop the most recent edit and return the patch that reverts it.
    pub(super) fn undo(&mut self) -> Option<HistoryPatch> {
        let entry = self.undo.pop_back()?;
        self.last = None;
        let patch = HistoryPatch {
            range: entry.start..entry.start + entry.inserted.len(),
            replacement: entry.removed.clone(),
            selection: entry.before_selection.clone(),
            selection_reversed: entry.before_reversed,
        };
        self.redo.push(entry);
        Some(patch)
    }

    /// Re-apply the most recently undone edit and return the patch that restores it.
    pub(super) fn redo(&mut self) -> Option<HistoryPatch> {
        let entry = self.redo.pop()?;
        self.last = None;
        let patch = HistoryPatch {
            range: entry.start..entry.start + entry.removed.len(),
            replacement: entry.inserted.clone(),
            selection: entry.after_selection.clone(),
            selection_reversed: entry.after_reversed,
        };
        self.undo.push_back(entry);
        Some(patch)
    }

    fn try_coalesce(&mut self, edit: &EditRecord<'_>) -> bool {
        let Some(prev) = self.undo.back_mut() else {
            return false;
        };
        match edit.kind {
            EditKind::Typing => {
                // Typing appends at the end of the group. IME composition replaces a tail of the
                // text this group inserted, so undo never restores uncommitted marked text.
                let prev_end = prev.start + prev.inserted.len();
                if edit.start < prev.start
                    || edit.start + edit.removed.len() != prev_end
                    || !prev.inserted.ends_with(edit.removed)
                {
                    return false;
                }
                prev.inserted.truncate(edit.start - prev.start);
                prev.inserted.push_str(edit.inserted);
                prev.after_selection = edit.after_selection.clone();
                prev.after_reversed = edit.after_reversed;
                true
            }
            EditKind::Deleting if edit.inserted.is_empty() && prev.inserted.is_empty() => {
                if edit.start + edit.removed.len() == prev.start {
                    prev.removed.insert_str(0, edit.removed);
                    prev.start = edit.start;
                    prev.after_selection = edit.after_selection.clone();
                    prev.after_reversed = edit.after_reversed;
                    return true;
                }
                if edit.start == prev.start {
                    prev.removed.push_str(edit.removed);
                    prev.after_selection = edit.after_selection.clone();
                    prev.after_reversed = edit.after_reversed;
                    return true;
                }
                false
            }
            EditKind::Deleting | EditKind::Other => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply_patch(text: &mut String, patch: &HistoryPatch) {
        text.replace_range(patch.range.clone(), &patch.replacement);
    }

    fn record_edit(
        history: &mut History,
        text: &mut String,
        range: Range<usize>,
        inserted: &str,
        kind: EditKind,
        at: Instant,
    ) {
        let removed = text[range.clone()].to_owned();
        text.replace_range(range.clone(), inserted);
        let caret = range.start + inserted.len();
        history.record(EditRecord {
            start: range.start,
            removed: &removed,
            inserted,
            before_selection: range,
            before_reversed: false,
            after_selection: caret..caret,
            after_reversed: false,
            kind,
            at,
        });
    }

    #[test]
    fn groups_contiguous_typing_and_splits_on_timeout_or_other() {
        let mut history = History::default();
        let mut text = String::new();
        let t0 = Instant::now();

        record_edit(&mut history, &mut text, 0..0, "a", EditKind::Typing, t0);
        let t_b = t0 + Duration::from_millis(100);
        record_edit(&mut history, &mut text, 1..1, "b", EditKind::Typing, t_b);
        let t1 = t_b + UNDO_GROUP_TIMEOUT + Duration::from_millis(10);
        record_edit(&mut history, &mut text, 2..2, "c", EditKind::Typing, t1);
        record_edit(&mut history, &mut text, 3..3, "\n", EditKind::Other, t1);
        record_edit(&mut history, &mut text, 4..4, "d", EditKind::Typing, t1);
        assert_eq!(text, "abc\nd");

        for expected in ["abc\n", "abc", "ab", ""] {
            let patch = history.undo();
            assert!(patch.is_some());
            if let Some(patch) = patch {
                apply_patch(&mut text, &patch);
            }
            assert_eq!(text, expected);
        }

        while let Some(patch) = history.redo() {
            apply_patch(&mut text, &patch);
        }
        assert_eq!(text, "abc\nd");
    }

    #[test]
    fn groups_ime_composition_after_committed_text() {
        let mut history = History::default();
        let mut text = "x".to_owned();
        let t0 = Instant::now();

        record_edit(&mut history, &mut text, 1..1, "你好", EditKind::Typing, t0);
        // The next composition marks "s", grows to "sh", and commits "是".
        record_edit(&mut history, &mut text, 7..7, "s", EditKind::Typing, t0);
        record_edit(&mut history, &mut text, 7..8, "sh", EditKind::Typing, t0);
        record_edit(&mut history, &mut text, 7..9, "是", EditKind::Typing, t0);
        assert_eq!(text, "x你好是");

        if let Some(patch) = history.undo() {
            apply_patch(&mut text, &patch);
        }
        assert_eq!(text, "x");
        assert!(history.undo().is_none());

        if let Some(patch) = history.redo() {
            apply_patch(&mut text, &patch);
        }
        assert_eq!(text, "x你好是");
    }

    #[test]
    fn groups_contiguous_backspaces_and_forward_deletes() {
        let mut history = History::default();
        let mut text = "abcde".to_owned();
        let t0 = Instant::now();

        record_edit(&mut history, &mut text, 4..5, "", EditKind::Deleting, t0);
        record_edit(&mut history, &mut text, 3..4, "", EditKind::Deleting, t0);
        assert_eq!(text, "abc");

        if let Some(patch) = history.undo() {
            apply_patch(&mut text, &patch);
        }
        assert_eq!(text, "abcde");

        history.break_group();
        record_edit(&mut history, &mut text, 0..1, "", EditKind::Deleting, t0);
        record_edit(&mut history, &mut text, 0..1, "", EditKind::Deleting, t0);
        assert_eq!(text, "cde");

        if let Some(patch) = history.undo() {
            apply_patch(&mut text, &patch);
        }
        assert_eq!(text, "abcde");
    }
}
