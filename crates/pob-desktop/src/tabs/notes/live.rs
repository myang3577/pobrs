//! Sends the notes to the build while the user types. While one change is on its way, the changes
//! after it wait together as one.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// The newest text that waits for the build, and the count of sends that did not end.
#[derive(Clone, Default)]
pub(super) struct NotesOutbox {
    waiting: Arc<Mutex<Option<String>>>,
    running: Arc<AtomicUsize>,
}

impl NotesOutbox {
    /// Puts `text` in the outbox. Returns `true` when a new send must start: a waiting text is
    /// replaced, and its send takes the newest text.
    pub(super) fn put(&self, text: String) -> bool {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        let start = waiting.is_none();
        *waiting = Some(text);
        if start {
            self.running.fetch_add(1, Ordering::SeqCst);
        }
        start
    }

    /// Takes the newest text for a send.
    pub(super) fn take(&self) -> Option<String> {
        self.waiting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    /// Marks a send as ended.
    pub(super) fn finish(&self) {
        let _ = self
            .running
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1));
    }

    /// Whether the build does not have the newest text yet.
    pub(super) fn is_pending(&self) -> bool {
        self.running.load(Ordering::SeqCst) > 0
    }

    /// Forgets all sends, when a new build replaced the build that they were for.
    pub(super) fn clear(&self) {
        let _ = self.take();
        self.running.store(0, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::NotesOutbox;

    #[test]
    fn changes_during_a_send_wait_together_and_keep_the_newest_text() {
        let outbox = NotesOutbox::default();
        assert!(outbox.put("a".to_owned()));
        assert_eq!(outbox.take().as_deref(), Some("a"));
        assert!(outbox.put("ab".to_owned()));
        assert!(!outbox.put("abc".to_owned()));
        outbox.finish();
        assert!(outbox.is_pending());
        assert_eq!(outbox.take().as_deref(), Some("abc"));
        outbox.finish();
        assert!(!outbox.is_pending());
    }

    #[test]
    fn clear_forgets_sends_of_a_replaced_build() {
        let outbox = NotesOutbox::default();
        assert!(outbox.put("old".to_owned()));
        outbox.clear();
        assert!(!outbox.is_pending());
        assert_eq!(outbox.take(), None);
    }
}
