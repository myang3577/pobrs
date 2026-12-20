//! The serialized background operation queue of [`SessionController`]: every edit, build
//! replacement, save, and view state write runs in order, and the session drops operations of a
//! replaced build. An operation that changes the build tells the sessions that the user changed
//! it. An operation that panics fails, the build keeps its state from before it, and the active
//! window shows the error dialog.

use gpui::Context;
use pob_session::settings::DesktopStatus;
use pob_session::{BuildSession, BuildView, ChangeSource, SessionError};

use crate::windows::crash::{self, CrashReport};

use super::{
    ActionOutcome, AscendancyEntry, BuildSource, EditOutcome, SessionController, SessionEvent,
    read_ascendancies,
};

/// Fresh status and views of an operation.
pub(super) struct OpResult {
    pub(super) status: DesktopStatus,
    pub(super) build: Option<BuildView>,
    pub(super) ascendancies: Vec<AscendancyEntry>,
    pub(super) notice: Option<String>,
    pub(super) replaces_build: bool,
    pub(super) saved: bool,
    pub(super) imported: Option<bool>,
    pub(super) startup_error: Option<String>,
    /// Why the build that the operation opened did not load. The window returns to the build
    /// list with it.
    pub(super) load_error: Option<String>,
}

/// What an operation changed.
pub(super) enum OpOutput {
    /// The status and views to cache.
    Views(Box<OpResult>),
    /// A view state write: only the dirty flag of the cached build changes, and the build
    /// revision stays the same.
    ViewState { is_dirty: bool },
    /// Nothing changed.
    Unchanged,
}

impl OpOutput {
    pub(super) fn views(result: OpResult) -> Self {
        Self::Views(Box::new(result))
    }

    /// The views after `build`, the result of an edit.
    pub(super) fn edited(
        session: &BuildSession,
        build: BuildView,
        notice: Option<String>,
        replaces_build: bool,
    ) -> Result<Self, SessionError> {
        let status = session.status()?;
        let ascendancies = read_ascendancies(session, status.session_status.active_game);
        Ok(Self::views(OpResult {
            status,
            build: Some(build),
            ascendancies,
            notice,
            replaces_build,
            saved: false,
            imported: None,
            startup_error: None,
            load_error: None,
        }))
    }

    /// The views after `outcome`, the result of an action. Reads the status and build that the
    /// action did not produce.
    pub(super) fn action(
        session: &BuildSession,
        outcome: ActionOutcome,
    ) -> Result<Self, SessionError> {
        let status = match outcome.status {
            Some(status) => status,
            None => session.status()?,
        };
        let build = match outcome.build {
            Some(build) => Some(build),
            None => session.build_view()?,
        };
        let ascendancies = read_ascendancies(session, status.session_status.active_game);
        Ok(Self::views(OpResult {
            status,
            build,
            ascendancies,
            notice: outcome.notice,
            replaces_build: outcome.replaces_build,
            saved: outcome.saved,
            imported: outcome.imported,
            startup_error: None,
            load_error: None,
        }))
    }
}

/// How an operation ended, for its completion callback.
pub(super) struct OpStatus {
    pub(super) ok: bool,
    pub(super) saved: bool,
    /// The error message of a failed operation. `None` when it succeeded or was dropped.
    pub(super) error: Option<String>,
    /// The build revision when the operation ended.
    pub(super) revision: u64,
}

impl OpStatus {
    const fn dropped(revision: u64) -> Self {
        Self {
            ok: false,
            saved: false,
            error: None,
            revision,
        }
    }

    pub(super) fn edit_outcome(self) -> EditOutcome {
        match (self.ok, self.error) {
            (true, _) => EditOutcome::Applied,
            (false, Some(message)) => EditOutcome::Failed(message),
            (false, None) => EditOutcome::Dropped,
        }
    }
}

pub(super) type OpWork = Box<dyn FnOnce(&BuildSession) -> Result<OpOutput, SessionError> + Send>;
pub(super) type OpCallback =
    Box<dyn FnOnce(OpStatus, &mut SessionController, &mut Context<SessionController>)>;

pub(super) struct PendingOp {
    pub(super) work: OpWork,
    pub(super) on_complete: Option<OpCallback>,
    pub(super) clear_error: bool,
    /// Whether a failure shows the error banner. Otherwise only the callback gets the error.
    pub(super) error_banner: bool,
    /// The session build generation that the operation is for. The session drops the operation
    /// when another build replaced that build first, also when an agent replaced it.
    pub(super) expected_generation: Option<u64>,
    /// Whether the operation edits the active build, which makes it dirty.
    pub(super) build_edit: bool,
}

/// The build revision and the edits submitted so far, including edits still in the queue.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct QuitRevision {
    build: u64,
    queued_edits: u64,
}

impl SessionController {
    pub(crate) const fn quit_revision(&self) -> QuitRevision {
        QuitRevision {
            build: self.build_revision,
            queued_edits: self.queued_edits,
        }
    }

    pub(super) fn enqueue(&mut self, op: PendingOp, cx: &mut Context<Self>) {
        if op.build_edit {
            self.queued_edits = self.queued_edits.saturating_add(1);
        }
        self.queue.push_back(op);
        if !self.running {
            self.start_next(cx);
        }
    }

    fn start_next(&mut self, cx: &mut Context<Self>) {
        if let Some(op) = self.queue.pop_front() {
            self.running = true;
            self.running_edit = op.build_edit;
            if op.clear_error {
                self.error = None;
            }
            let active = self.session.clone();
            let session = match op.expected_generation {
                Some(generation) => self.session.for_generation(generation),
                None => self.session.clone(),
            };
            let bg = cx.background_executor().spawn(async move {
                let before = active.revision().ok();
                let result = crash::guard(|| (op.work)(&session));
                // An agent change between the two reads also counts, as the queue cannot tell
                // the two apart.
                let changed = active.revision().ok() != before;
                if changed {
                    active.notify_change(ChangeSource::User);
                }
                (result, changed)
            });
            let on_complete = op.on_complete;
            let error_banner = op.error_banner;
            let task = cx.spawn(async move |this, cx| {
                let (result, changed) = bg.await;
                let _ = this.update(cx, |session, cx| {
                    if changed {
                        session.agent_activity = None;
                    }
                    session.finish_op(result, error_banner, on_complete, cx);
                });
            });
            self.active_task = Some(task);
            cx.notify();
            return;
        }
        self.running = false;
        self.running_edit = false;
        self.loading_startup = false;
        self.active_task = None;
        cx.notify();
    }

    fn finish_op(
        &mut self,
        result: Result<Result<OpOutput, SessionError>, CrashReport>,
        error_banner: bool,
        on_complete: Option<OpCallback>,
        cx: &mut Context<Self>,
    ) {
        self.loading_startup = false;
        // The error dialog shows the panic, so the error banner does not.
        let (result, error_banner) = match result {
            Ok(result) => (result, error_banner),
            Err(report) => (crash::operation_failed(report, cx), false),
        };
        let status = match result {
            Ok(OpOutput::Views(outcome)) => self.apply_views(*outcome, cx),
            Ok(OpOutput::ViewState { is_dirty }) => {
                if let Some(build) = self.build.as_mut() {
                    build.session.is_dirty = is_dirty;
                }
                OpStatus {
                    ok: true,
                    saved: false,
                    error: None,
                    revision: self.build_revision,
                }
            }
            Ok(OpOutput::Unchanged) => OpStatus {
                ok: true,
                saved: false,
                error: None,
                revision: self.build_revision,
            },
            Err(SessionError::BuildReplaced) => OpStatus::dropped(self.build_revision),
            Err(err) => {
                let message = err.to_string();
                if error_banner {
                    self.notice = None;
                    self.error = Some(message.clone());
                    cx.emit(SessionEvent::Updated);
                }
                OpStatus {
                    ok: false,
                    saved: false,
                    error: Some(message),
                    revision: self.build_revision,
                }
            }
        };
        if let Some(callback) = on_complete {
            callback(status, self, cx);
        }
        self.start_next(cx);
    }

    fn apply_views(&mut self, outcome: OpResult, cx: &mut Context<Self>) -> OpStatus {
        let generation = outcome.status.session_status.build_generation;
        // Only an agent import replaces the build without a replacing operation of the window.
        let agent_import = !outcome.replaces_build && generation != self.session_generation;
        let replaces_build = outcome.replaces_build || agent_import;
        self.session_generation = generation;
        self.status = Some(outcome.status);
        self.build = outcome.build;
        self.ascendancies = outcome.ascendancies;
        self.build_revision = self.build_revision.saturating_add(1);
        if replaces_build {
            self.build_generation = self.build_generation.saturating_add(1);
            self.source = if outcome.imported.is_some() || agent_import {
                BuildSource::Imported
            } else {
                BuildSource::NewOrLoaded
            };
        }
        self.error = outcome.startup_error;
        self.notice = outcome.notice;
        if let Some(message) = outcome.load_error {
            self.failed_load = Some(message);
            cx.emit(SessionEvent::LoadFailed);
        }
        if replaces_build {
            cx.emit(SessionEvent::BuildReplaced);
        }
        if outcome.saved {
            cx.emit(SessionEvent::Saved);
        }
        if let Some(evaluated) = outcome.imported {
            cx.emit(SessionEvent::Imported { evaluated });
        }
        cx.emit(SessionEvent::Updated);
        OpStatus {
            ok: true,
            saved: outcome.saved,
            error: None,
            revision: self.build_revision,
        }
    }
}
