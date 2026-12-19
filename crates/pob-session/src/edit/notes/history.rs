//! The undo history of the notes editor, as upstream `EditControl` has one.

use super::visible::NotesText;

/// Undo states of upstream `UndoHandler`: the current state and 100 before it.
const MAX_STATES: usize = 101;

/// Each change of the notes is a state. A change that comes from outside the editor, such as an
/// undo of the build, starts a new history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotesHistory {
    states: Vec<NotesText>,
    index: usize,
}

impl NotesHistory {
    /// A history whose only state is `text` with the caret at its end.
    #[must_use]
    pub fn new(text: &str) -> Self {
        Self {
            states: vec![NotesText::at_end(text.to_owned())],
            index: 0,
        }
    }

    /// Starts a new history when `text` is not the current state.
    pub fn follow(&mut self, text: &str) {
        if self
            .states
            .get(self.index)
            .is_none_or(|state| state.text != text)
        {
            *self = Self::new(text);
        }
    }

    /// Adds the state after a change of the notes. It drops the states that Redo would restore.
    pub fn record(&mut self, state: NotesText) {
        self.states.truncate(self.index + 1);
        self.states.push(state);
        if self.states.len() > MAX_STATES {
            let extra = self.states.len() - MAX_STATES;
            self.states.drain(..extra);
        }
        self.index = self.states.len() - 1;
    }

    /// The state that Undo restores. `None` when there is none.
    pub fn undo(&mut self) -> Option<&NotesText> {
        let index = self.index.checked_sub(1)?;
        self.index = index;
        self.states.get(index)
    }

    /// The state that Redo restores. `None` when there is none.
    pub fn redo(&mut self) -> Option<&NotesText> {
        let index = self.index + 1;
        let state = self.states.get(index)?;
        self.index = index;
        Some(state)
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_STATES, NotesHistory, NotesText};

    fn state(text: &str) -> NotesText {
        NotesText::at_end(text.to_owned())
    }

    #[test]
    fn undo_and_redo_walk_the_recorded_states() {
        let mut history = NotesHistory::new("a");
        history.record(state("ab"));
        history.record(state("abc"));
        assert_eq!(history.undo().map(|s| s.text.as_str()), Some("ab"));
        assert_eq!(history.undo().map(|s| s.text.as_str()), Some("a"));
        assert_eq!(history.undo(), None);
        assert_eq!(history.redo().map(|s| s.text.as_str()), Some("ab"));
        history.record(state("abX"));
        assert_eq!(history.redo(), None);
    }

    #[test]
    fn keeps_the_current_state_and_100_before_it() {
        let mut history = NotesHistory::new("0");
        for n in 1..=150 {
            history.record(state(&n.to_string()));
        }
        let mut undone = 0;
        while history.undo().is_some() {
            undone += 1;
        }
        assert_eq!(undone, MAX_STATES - 1);
    }

    #[test]
    fn a_change_from_outside_starts_a_new_history() {
        let mut history = NotesHistory::new("a");
        history.record(state("ab"));
        history.follow("ab");
        assert_eq!(history.undo().map(|s| s.text.as_str()), Some("a"));
        history.follow("other");
        assert_eq!(history.undo(), None);
    }
}
