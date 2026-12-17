//! Coordinates confirmation when closing a desktop session.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::Workbench;

#[derive(Debug, Default)]
struct GuardFlags {
    close_confirmed: AtomicBool,
    prompt_open: AtomicBool,
}

/// Records that the user answered the question about unsaved changes, so the close or exit that
/// follows does not ask again, and whether the question is open.
#[derive(Debug, Default)]
pub struct CloseGuard {
    flags: Arc<GuardFlags>,
}

/// The open question. Dropping it closes the prompt, so a dialog that drops its callback
/// without a call does not block closing and quitting for good.
#[derive(Debug)]
pub struct ClosePrompt {
    flags: Arc<GuardFlags>,
}

impl ClosePrompt {
    /// Records the answer of the prompt and closes it.
    pub fn close(self, confirmed: bool) {
        if confirmed {
            self.flags.close_confirmed.store(true, Ordering::SeqCst);
        }
    }
}

impl Drop for ClosePrompt {
    fn drop(&mut self) {
        self.flags.prompt_open.store(false, Ordering::SeqCst);
    }
}

impl CloseGuard {
    /// Marks the question open. Returns `None` when it is already open, so a second close
    /// or quit request does not show a second prompt.
    #[must_use]
    pub fn open_prompt(&self) -> Option<ClosePrompt> {
        self.flags
            .prompt_open
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .ok()
            .map(|_| ClosePrompt {
                flags: Arc::clone(&self.flags),
            })
    }

    /// Returns whether closing or quitting must ask the user first.
    #[must_use]
    pub fn must_prompt(&self, state: Option<&Workbench>) -> bool {
        self.must_prompt_for_dirty(state.is_some_and(Workbench::is_dirty))
    }

    /// Returns whether the current dirty state requires confirmation.
    #[must_use]
    pub fn must_prompt_for_dirty(&self, dirty: bool) -> bool {
        dirty && !self.flags.close_confirmed.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::CloseGuard;
    use crate::tests::loaded_state;

    #[test]
    fn prompts_only_for_a_dirty_build_until_the_close_is_confirmed()
    -> Result<(), Box<dyn std::error::Error>> {
        let guard = CloseGuard::default();
        assert!(!guard.must_prompt(None), "no state means nothing to lose");

        let state = loaded_state().map_err(|err| err.to_string())?;
        assert!(
            !guard.must_prompt(Some(&state)),
            "a clean build closes at once"
        );

        state.update_notes("Unsaved".to_owned())?;
        assert!(guard.must_prompt(Some(&state)));

        guard.open_prompt().ok_or("prompt open")?.close(true);
        assert!(
            !guard.must_prompt(Some(&state)),
            "the confirmed exit does not prompt again"
        );
        Ok(())
    }

    #[test]
    fn opens_one_prompt_at_a_time() -> Result<(), Box<dyn std::error::Error>> {
        let guard = CloseGuard::default();
        let lease = guard.open_prompt().ok_or("first prompt")?;
        assert!(
            guard.open_prompt().is_none(),
            "a second request while open shows no prompt"
        );

        lease.close(false);
        assert!(!guard.flags.prompt_open.load(Ordering::SeqCst));
        let lease = guard.open_prompt().ok_or("prompt after cancel")?;
        lease.close(true);
        assert!(!guard.must_prompt(None));
        assert!(guard.flags.close_confirmed.load(Ordering::SeqCst));
        assert!(!guard.flags.prompt_open.load(Ordering::SeqCst));
        Ok(())
    }

    #[test]
    fn dropping_an_unanswered_prompt_closes_it() -> Result<(), Box<dyn std::error::Error>> {
        let guard = CloseGuard::default();
        let lease = guard.open_prompt().ok_or("first prompt")?;
        assert!(guard.flags.prompt_open.load(Ordering::SeqCst));

        drop(lease);
        assert!(!guard.flags.prompt_open.load(Ordering::SeqCst));
        assert!(
            !guard.flags.close_confirmed.load(Ordering::SeqCst),
            "a dropped prompt does not close the app"
        );
        assert!(
            guard.open_prompt().is_some(),
            "the next request prompts again"
        );
        Ok(())
    }
}
