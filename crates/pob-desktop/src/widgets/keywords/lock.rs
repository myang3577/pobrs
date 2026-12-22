//! Alt-lock for floating tooltips: freezes a tooltip's payload and anchor when Alt goes down while
//! it is visible, and unlocks on Alt release, Escape, or window deactivation.

use std::sync::Arc;

use gpui::{App, Window};

use super::state;

/// Step returned by [`TooltipLock::step`] for callers whose capture needs `&mut self`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LockStep {
    /// Not locked (either Alt is not held, or Alt went down with no tooltip visible).
    Idle,
    /// A new Alt hold just started; call [`TooltipLock::capture`] with the currently visible
    /// tooltip payload (if any).
    Capture,
    /// Currently locked; keep rendering the frozen payload.
    Locked,
    /// A previously locked tooltip just unlocked; reconcile live hover.
    Unlocked,
}

/// Outcome of synchronizing a [`TooltipLock`] with the window's current Alt-inspect state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LockSync {
    /// Whether the tooltip is locked after synchronizing.
    pub(crate) locked: bool,
    /// Whether a previously locked tooltip just unlocked on this call.
    pub(crate) unlocked: bool,
}

/// Frozen payload paired with the token that keeps the window's global lock state active until
/// this entry is cleared, unlocked, or dropped.
struct LockedValue<T> {
    value: T,
    _token: Option<Arc<()>>,
}

/// Holds a floating tooltip's frozen payload `T` while Alt locks it in place so the pointer can
/// move into the tooltip and hover its keywords.
pub(crate) struct TooltipLock<T> {
    /// The lock epoch last observed. Prevents a tooltip that opens after Alt went down from
    /// locking mid-hold.
    seen_epoch: Option<u64>,
    /// The frozen payload while locked for `seen_epoch`.
    locked: Option<LockedValue<T>>,
}

impl<T> Default for TooltipLock<T> {
    fn default() -> Self {
        Self {
            seen_epoch: None,
            locked: None,
        }
    }
}

impl<T> TooltipLock<T> {
    /// Whether the tooltip is currently locked.
    #[must_use]
    pub(crate) const fn is_locked(&self) -> bool {
        self.locked.is_some()
    }

    /// Whether another floating tooltip in `window` is currently Alt-locked, so this unlocked
    /// tooltip should stay hidden until the lock releases.
    #[must_use]
    pub(crate) fn blocked_by_other(&self, window: &Window, cx: &App) -> bool {
        !self.is_locked() && state::has_locked_tooltip(window, cx)
    }

    /// The frozen payload while locked.
    #[must_use]
    pub(crate) const fn locked(&self) -> Option<&T> {
        match &self.locked {
            Some(entry) => Some(&entry.value),
            None => None,
        }
    }

    /// Mutable access to the frozen payload while locked (for example to populate an in-flight
    /// async tooltip load that started before Alt went down).
    pub(crate) fn locked_mut(&mut self) -> Option<&mut T> {
        self.locked.as_mut().map(|entry| &mut entry.value)
    }

    /// Unlocks immediately (for example when a modal opens, the build changes, or the view pans).
    /// Keeps `seen_epoch` so the tooltip does not re-lock during the same Alt hold.
    pub(crate) fn clear(&mut self) {
        self.locked = None;
    }

    /// Advances the lock state for `window` without running a closure. When this returns
    /// [`LockStep::Capture`], call [`capture`](Self::capture) with the currently visible tooltip.
    pub(crate) fn step(&mut self, window: &Window, cx: &App) -> LockStep {
        let Some(epoch) = state::lock_token(window, cx) else {
            self.seen_epoch = None;
            return if self.locked.take().is_some() {
                LockStep::Unlocked
            } else {
                LockStep::Idle
            };
        };
        if self.seen_epoch != Some(epoch) {
            self.seen_epoch = Some(epoch);
            self.locked = None;
            return LockStep::Capture;
        }
        if self.locked.is_some() {
            LockStep::Locked
        } else {
            LockStep::Idle
        }
    }

    /// Stores the frozen tooltip payload for the epoch just started by [`LockStep::Capture`].
    /// Returns whether a tooltip was locked.
    pub(crate) fn capture(&mut self, value: Option<T>, cx: &App) -> bool {
        self.locked = value.map(|value| LockedValue {
            value,
            _token: state::acquire_tooltip_lock(cx),
        });
        self.locked.is_some()
    }

    /// Synchronizes the lock with the window's current Alt-inspect state. When a new Alt hold
    /// begins, calls `capture` once to freeze the currently visible tooltip (if any).
    pub(crate) fn sync(
        &mut self,
        window: &Window,
        cx: &App,
        capture: impl FnOnce() -> Option<T>,
    ) -> LockSync {
        match self.step(window, cx) {
            LockStep::Capture => LockSync {
                locked: self.capture(capture(), cx),
                unlocked: false,
            },
            LockStep::Locked => LockSync {
                locked: true,
                unlocked: false,
            },
            LockStep::Unlocked => LockSync {
                locked: false,
                unlocked: true,
            },
            LockStep::Idle => LockSync {
                locked: false,
                unlocked: false,
            },
        }
    }
}
