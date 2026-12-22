//! The error and crash handling of the app, as upstream `Launch.lua` shows script errors.
//!
//! [`install`] sets a panic hook that writes a crash log to `logs/` of the user folder. The edit
//! queue and the reads of a session run their work in [`guard`], so a panic there stops only that
//! operation: the build keeps its state from before it, and the active window shows the error
//! dialog. The hook sends the other panics to the active window. A panic on the UI thread stops
//! the app; the hook records it, and the next launch shows it.

mod hook;
mod log;
#[cfg(test)]
mod tests;

use std::collections::VecDeque;
use std::path::PathBuf;

use gpui::{App, Global};
use pob_session::SessionError;

pub use hook::{guard, install, serve, set_logs_dir};

/// When the error of a [`CrashReport`] happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrashKind {
    /// An operation of a session panicked. The build keeps its state from before it.
    Operation,
    /// Another task panicked, and the app runs on.
    Task,
    /// The last launch stopped with this error.
    LastLaunch,
}

/// A panic for the error dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrashReport {
    /// When the error happened.
    pub kind: CrashKind,
    /// The panic message and its source location.
    pub message: String,
    /// The text of the crash log, which Copy copies.
    pub log: String,
    /// The crash log file. `None` when the app has no user folder yet or cannot write the log.
    pub log_file: Option<PathBuf>,
}

impl CrashReport {
    /// What the error did to the open builds, for the error dialog.
    #[must_use]
    pub const fn consequence(&self) -> &'static str {
        match self.kind {
            CrashKind::Operation => {
                "An internal error interrupted the operation. Your build was restored to its \
                 previous state, including unsaved changes—save your build to keep them."
            }
            CrashKind::Task => "A background task stopped because of an internal error.",
            CrashKind::LastLaunch => {
                "pobrs closed unexpectedly due to an internal error. Any unsaved changes were lost."
            }
        }
    }
}

/// The reports that no window shows yet. The active window takes them.
#[derive(Default)]
pub(crate) struct PendingCrashes(VecDeque<CrashReport>);

impl Global for PendingCrashes {}

impl PendingCrashes {
    /// The oldest report that no window shows yet.
    pub(crate) fn take(cx: &mut App) -> Option<CrashReport> {
        // A change of the global notifies each window, so only a report changes it.
        if cx.try_global::<Self>()?.0.is_empty() {
            return None;
        }
        cx.global_mut::<Self>().0.pop_front()
    }
}

/// Queues `report` for the error dialog of the active window.
pub fn show(report: CrashReport, cx: &mut App) {
    cx.default_global::<PendingCrashes>().0.push_back(report);
}

/// Shows `report` of a session operation that panicked in the error dialog of the active window.
/// Returns the error of the operation.
///
/// # Errors
///
/// Always returns [`SessionError::Internal`].
pub fn operation_failed<T>(report: CrashReport, cx: &mut App) -> Result<T, SessionError> {
    let error = SessionError::Internal(report.message.clone());
    show(report, cx);
    Err(error)
}
