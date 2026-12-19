//! Sends a live edit, such as the notes or the custom modifiers, to the build while the user types.
//! While one change is on its way, the changes after it wait together as one.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use gpui::{App, Entity};
use pob_build::BuildError;
use pob_session::{BuildSession, BuildView, SessionError};

use super::SessionController;

/// The edit that sends a value to the build.
pub(crate) type Apply<T> = fn(&BuildSession, T) -> Result<BuildView, SessionError>;

/// The newest value that waits for the build, and the count of sends that did not end.
pub(crate) struct Outbox<T> {
    waiting: Arc<Mutex<Option<T>>>,
    running: Arc<AtomicUsize>,
}

impl<T> Clone for Outbox<T> {
    fn clone(&self) -> Self {
        Self {
            waiting: Arc::clone(&self.waiting),
            running: Arc::clone(&self.running),
        }
    }
}

impl<T> Default for Outbox<T> {
    fn default() -> Self {
        Self {
            waiting: Arc::new(Mutex::new(None)),
            running: Arc::new(AtomicUsize::new(0)),
        }
    }
}

impl<T> Outbox<T> {
    /// Puts `value` in the outbox. Returns `true` when a new send must start: a waiting value is
    /// replaced, and its send takes the newest value.
    pub(crate) fn put(&self, value: T) -> bool {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        let start = waiting.is_none();
        *waiting = Some(value);
        if start {
            self.running.fetch_add(1, Ordering::SeqCst);
        }
        start
    }

    /// Takes the newest value for a send.
    pub(crate) fn take(&self) -> Option<T> {
        self.waiting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    /// Marks a send as ended.
    pub(crate) fn finish(&self) {
        let _ = self
            .running
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1));
    }

    /// Whether the build does not have the newest value yet.
    pub(crate) fn is_pending(&self) -> bool {
        self.running.load(Ordering::SeqCst) > 0
    }

    /// Forgets all sends, when a new build replaced the build that they were for.
    pub(crate) fn clear(&self) {
        let _ = self.take();
        self.running.store(0, Ordering::SeqCst);
    }
}

impl<T: Send + 'static> Outbox<T> {
    /// Puts `value` in the outbox and, when no send waits, queues an edit that sends the newest
    /// value with `apply`.
    pub(crate) fn send(
        &self,
        value: T,
        session: &Entity<SessionController>,
        apply: Apply<T>,
        cx: &mut App,
    ) {
        if !self.put(value) {
            return;
        }
        let outbox = self.clone();
        session.update(cx, |session, cx| {
            session.run_edit(
                move |session| {
                    let sent = match outbox.take() {
                        Some(value) => apply(session, value),
                        None => session
                            .build_view()?
                            .ok_or_else(|| BuildError::NoActiveBuild.into()),
                    };
                    outbox.finish();
                    sent
                },
                cx,
            );
        });
    }
}

#[cfg(test)]
mod tests {
    use super::Outbox;

    #[test]
    fn changes_during_a_send_wait_together_and_keep_the_newest_text() {
        let outbox = Outbox::default();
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
        let outbox = Outbox::default();
        assert!(outbox.put("old".to_owned()));
        outbox.clear();
        assert!(!outbox.is_pending());
        assert_eq!(outbox.take(), None);
    }
}
