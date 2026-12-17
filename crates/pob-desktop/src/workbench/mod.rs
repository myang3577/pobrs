//! GPUI entity owning [`pob_workbench::Workbench`] and serializing background work.
//!
//! Tabs read cached view models synchronously, dispatch edits through [`WorkbenchStore::run_edit`]
//! or [`WorkbenchStore::run_action`], and run read-only work through [`WorkbenchStore::query`].

mod commands;
mod imports;
mod sharing;

use std::collections::VecDeque;
use std::path::PathBuf;

use gpui::{App, Context, EventEmitter, Task};
use pob_core::Game;
use pob_workbench::settings::DesktopStatus;
use pob_workbench::settings::view_state::ViewStateChange;
use pob_workbench::{BuildView, Workbench, WorkbenchError};

use commands::read_ascendancies;

/// An ascendancy or bloodline read from the active passive tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AscendancyEntry {
    /// Display name.
    pub name: String,
    /// What selects this ascendancy.
    pub kind: AscendancyKind,
}

/// Ownership of an [`AscendancyEntry`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AscendancyKind {
    /// Standard ascendancy belonging to a character class.
    Class {
        /// Display name of the owning class.
        class_name: String,
    },
    /// Secondary ascendancy (`PoE` 1 bloodline) available to every class.
    Bloodline {
        /// Secondary ascendancy ID.
        id: u32,
        /// Whether players can no longer obtain it.
        legacy: bool,
    },
}

/// Result returned by a queued [`WorkbenchStore::run_action`] operation.
#[derive(Debug, Default)]
pub struct ActionOutcome {
    /// Updated build view, when the action already produced one.
    pub build: Option<BuildView>,
    /// Updated desktop status, when the action already produced one.
    pub status: Option<DesktopStatus>,
    /// Optional status banner message.
    pub notice: Option<String>,
    /// Whether the active build was replaced (new build, game switch, load, or import).
    pub replaces_build: bool,
    /// Whether the active build was saved to disk.
    pub saved: bool,
    /// Whether the action imported a calculated build. `None` when it imported nothing.
    pub imported: Option<bool>,
}

/// Events emitted by [`WorkbenchStore`] after background state updates complete.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkbenchEvent {
    /// View models or status changed.
    Updated,
    /// A new, loaded, or imported build replaced the previous active build.
    BuildReplaced,
    /// The active build was saved.
    Saved,
    /// An import replaced the active build. `evaluated` tells whether it was calculated.
    Imported {
        /// Whether game data calculated the imported build.
        evaluated: bool,
    },
}

pub(super) struct OpResult {
    pub(super) status: DesktopStatus,
    pub(super) build: Option<BuildView>,
    pub(super) ascendancies: Vec<AscendancyEntry>,
    pub(super) notice: Option<String>,
    pub(super) replaces_build: bool,
    pub(super) saved: bool,
    pub(super) imported: Option<bool>,
    pub(super) startup_error: Option<String>,
}

pub(super) struct OpStatus {
    pub(super) ok: bool,
    pub(super) saved: bool,
    pub(super) revision: u64,
}

pub(super) type OpWork =
    Box<dyn FnOnce(&Workbench) -> Result<Option<OpResult>, WorkbenchError> + Send>;
pub(super) type OpCallback = Box<dyn FnOnce(OpStatus, &mut Context<WorkbenchStore>)>;

pub(super) struct PendingOp {
    pub(super) work: OpWork,
    pub(super) on_complete: Option<OpCallback>,
    pub(super) clear_error: bool,
    pub(super) expected_generation: Option<u64>,
    /// Whether the operation edits the active build, which makes it dirty.
    pub(super) build_edit: bool,
}

/// Central GPUI state entity for `pob-desktop`.
pub struct WorkbenchStore {
    workbench: Workbench,
    status: Option<DesktopStatus>,
    build: Option<BuildView>,
    ascendancies: Vec<AscendancyEntry>,
    build_revision: u64,
    build_generation: u64,
    error: Option<String>,
    notice: Option<String>,
    queue: VecDeque<PendingOp>,
    running: bool,
    running_edit: bool,
    loading_startup: bool,
    active_task: Option<Task<()>>,
}

impl EventEmitter<WorkbenchEvent> for WorkbenchStore {}

impl WorkbenchStore {
    /// Creates a store wrapping `workbench` and queues startup data loading and last-build
    /// restoration on the background executor.
    #[must_use]
    pub fn new(
        workbench: Workbench,
        bundled_data_dir: Result<PathBuf, WorkbenchError>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut store = Self::from_workbench(workbench);
        store.load_startup(bundled_data_dir, cx);
        store
    }

    /// Creates a store wrapping an already-prepared `workbench` without running startup restores.
    #[must_use]
    pub fn from_workbench(workbench: Workbench) -> Self {
        let status = workbench.status().ok();
        let active_game = status
            .as_ref()
            .map_or(Game::Poe1, |entry| entry.status.active_game);
        let ascendancies = read_ascendancies(&workbench, active_game);
        let build = workbench.build_view().ok().flatten();
        Self {
            workbench,
            status,
            build,
            ascendancies,
            build_revision: 1,
            build_generation: 0,
            error: None,
            notice: None,
            queue: VecDeque::new(),
            running: false,
            running_edit: false,
            loading_startup: false,
            active_task: None,
        }
    }

    /// Underlying thread-safe [`Workbench`] handle.
    #[must_use]
    pub const fn workbench(&self) -> &Workbench {
        &self.workbench
    }

    /// Latest desktop status snapshot.
    #[must_use]
    pub const fn status(&self) -> Option<&DesktopStatus> {
        self.status.as_ref()
    }

    /// Active game (`PoE` 1 by default before status loads).
    #[must_use]
    pub fn active_game(&self) -> Game {
        self.status
            .as_ref()
            .map_or(Game::Poe1, |status| status.status.active_game)
    }

    /// Active build view when it belongs to [`Self::active_game`].
    #[must_use]
    pub fn build(&self) -> Option<&BuildView> {
        let game = self.active_game();
        self.build.as_ref().filter(|build| build.game == game)
    }

    /// Ascendancies and bloodlines of the active game's passive tree.
    #[must_use]
    pub fn ascendancies(&self) -> &[AscendancyEntry] {
        &self.ascendancies
    }

    /// Monotonically increasing revision bumped on every build update.
    #[must_use]
    pub const fn build_revision(&self) -> u64 {
        self.build_revision
    }

    /// Monotonically increasing counter bumped whenever the active build is replaced.
    #[must_use]
    pub const fn build_generation(&self) -> u64 {
        self.build_generation
    }

    /// Current error banner message, if any.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Current status notice banner message, if any.
    #[must_use]
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    /// Whether the active build has unsaved changes, including build edits that wait in the queue.
    #[must_use]
    pub fn is_dirty(&self) -> bool {
        self.has_pending_edits()
            || self.build().is_some_and(|build| build.session.is_dirty)
            || self.workbench.is_dirty()
    }

    /// Whether a build edit runs or waits in the queue.
    #[must_use]
    pub fn has_pending_edits(&self) -> bool {
        self.running_edit || self.queue.iter().any(|op| op.build_edit)
    }

    /// Whether a queued mutation or startup task is running.
    #[must_use]
    pub const fn is_busy(&self) -> bool {
        self.running
    }

    /// Whether startup data loading is still in progress.
    #[must_use]
    pub const fn is_loading_startup(&self) -> bool {
        self.loading_startup
    }

    /// Whether game data is loaded for `game`.
    #[must_use]
    pub fn is_data_loaded(&self, game: Game) -> bool {
        self.status
            .as_ref()
            .is_some_and(|status| status.status.loaded_games.contains(&game))
    }

    /// Sets the error banner message and notifies observers.
    pub fn set_error(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        self.error = Some(message.into());
        self.notice = None;
        cx.notify();
    }

    /// Clears the error banner message and notifies observers.
    pub fn clear_error(&mut self, cx: &mut Context<Self>) {
        if self.error.take().is_some() {
            cx.notify();
        }
    }

    /// Sets the status notice banner message and notifies observers.
    pub fn set_notice(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        self.notice = Some(message.into());
        cx.notify();
    }

    /// Clears the status notice banner message and notifies observers.
    pub fn clear_notice(&mut self, cx: &mut Context<Self>) {
        if self.notice.take().is_some() {
            cx.notify();
        }
    }

    /// Runs a read-only calculation on the background executor without blocking the edit queue.
    pub fn query<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Workbench) -> Result<T, WorkbenchError> + Send + 'static,
        cx: &App,
    ) -> Task<Result<T, WorkbenchError>> {
        let workbench = self.workbench.clone();
        cx.background_executor()
            .spawn(async move { work(&workbench) })
    }

    /// Persists a non-undoable view state change and updates the cached view state and dirty flag
    /// without bumping [`Self::build_revision`].
    pub fn set_view_state(&mut self, change: ViewStateChange, cx: &mut Context<Self>) {
        if let Some(build) = self.build.as_mut() {
            apply_view_state_local(build, &change);
        }
        let expected_generation = self.build_generation;
        let workbench = self.workbench.clone();
        let bg = cx
            .background_executor()
            .spawn(async move { workbench.set_view_state(change) });
        cx.spawn(async move |this, cx| {
            let result = bg.await;
            let _ = this.update(cx, |store, cx| {
                if store.build_generation != expected_generation {
                    return;
                }
                if let Ok(changed) = result
                    && let Some(build) = store.build.as_mut()
                {
                    build.session.is_dirty = changed.is_dirty;
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// Queues a build edit on the background executor and updates cached view models.
    pub fn run_edit(
        &mut self,
        work: impl FnOnce(&Workbench) -> Result<BuildView, WorkbenchError> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        self.run_edit_with_notice(None, false, work, cx);
    }

    /// Queues a build edit with an optional notice banner and replacement flag.
    pub fn run_edit_with_notice(
        &mut self,
        notice: Option<String>,
        replaces_build: bool,
        work: impl FnOnce(&Workbench) -> Result<BuildView, WorkbenchError> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let expected_generation = (!replaces_build).then_some(self.build_generation);
        self.enqueue(
            PendingOp {
                work: Box::new(move |workbench| {
                    let build = work(workbench)?;
                    let status = workbench.status()?;
                    let ascendancies = read_ascendancies(workbench, status.status.active_game);
                    Ok(Some(OpResult {
                        status,
                        build: Some(build),
                        ascendancies,
                        notice,
                        replaces_build,
                        saved: false,
                        imported: None,
                        startup_error: None,
                    }))
                }),
                on_complete: None,
                clear_error: true,
                expected_generation,
                build_edit: !replaces_build,
            },
            cx,
        );
    }

    /// Queues a workbench action on the background executor and refreshes cached status and build.
    pub fn run_action(
        &mut self,
        work: impl FnOnce(&Workbench) -> Result<ActionOutcome, WorkbenchError> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        self.enqueue(Self::action_op(work, None), cx);
    }

    /// Queues a workbench action like [`Self::run_action`] and calls `on_complete(ok, cx)` when it
    /// ends. The callback runs inside an update of the store, so it must not update the store.
    pub fn run_action_then(
        &mut self,
        work: impl FnOnce(&Workbench) -> Result<ActionOutcome, WorkbenchError> + Send + 'static,
        on_complete: impl FnOnce(bool, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let callback: OpCallback = Box::new(move |status, cx| on_complete(status.ok, cx));
        self.enqueue(Self::action_op(work, Some(callback)), cx);
    }

    fn action_op(
        work: impl FnOnce(&Workbench) -> Result<ActionOutcome, WorkbenchError> + Send + 'static,
        on_complete: Option<OpCallback>,
    ) -> PendingOp {
        PendingOp {
            work: Box::new(move |workbench| {
                let outcome = work(workbench)?;
                let status = match outcome.status {
                    Some(status) => status,
                    None => workbench.status()?,
                };
                let build = match outcome.build {
                    Some(build) => Some(build),
                    None => workbench.build_view()?,
                };
                let ascendancies = read_ascendancies(workbench, status.status.active_game);
                Ok(Some(OpResult {
                    status,
                    build,
                    ascendancies,
                    notice: outcome.notice,
                    replaces_build: outcome.replaces_build,
                    saved: outcome.saved,
                    imported: outcome.imported,
                    startup_error: None,
                }))
            }),
            on_complete,
            clear_error: true,
            expected_generation: None,
            build_edit: false,
        }
    }

    /// Queues startup data loading, last-build restoration, and initial evaluation.
    pub fn load_startup(
        &mut self,
        bundled_data_dir: Result<PathBuf, WorkbenchError>,
        cx: &mut Context<Self>,
    ) {
        self.loading_startup = true;
        self.enqueue(
            PendingOp {
                work: Box::new(move |workbench| {
                    workbench.restore_data_dirs(&bundled_data_dir);
                    workbench.reopen_last_build();
                    let status = workbench.status()?;
                    let build = workbench.build_view()?;
                    let ascendancies = read_ascendancies(workbench, status.status.active_game);
                    let startup_error = status.last_build_error.clone();
                    Ok(Some(OpResult {
                        status,
                        build,
                        ascendancies,
                        notice: None,
                        replaces_build: true,
                        saved: false,
                        imported: None,
                        startup_error,
                    }))
                }),
                on_complete: Some(Box::new(|_, cx| cx.notify())),
                clear_error: false,
                expected_generation: None,
                build_edit: false,
            },
            cx,
        );
    }

    pub(super) fn enqueue(&mut self, op: PendingOp, cx: &mut Context<Self>) {
        self.queue.push_back(op);
        if !self.running {
            self.start_next(cx);
        }
    }

    fn start_next(&mut self, cx: &mut Context<Self>) {
        while let Some(op) = self.queue.pop_front() {
            if op
                .expected_generation
                .is_some_and(|expected| expected != self.build_generation)
            {
                if let Some(callback) = op.on_complete {
                    callback(
                        OpStatus {
                            ok: false,
                            saved: false,
                            revision: self.build_revision,
                        },
                        cx,
                    );
                }
                continue;
            }
            self.running = true;
            self.running_edit = op.build_edit;
            if op.clear_error {
                self.error = None;
            }
            let workbench = self.workbench.clone();
            let bg = cx
                .background_executor()
                .spawn(async move { (op.work)(&workbench) });
            let on_complete = op.on_complete;
            let task = cx.spawn(async move |this, cx| {
                let result = bg.await;
                let _ = this.update(cx, |store, cx| {
                    store.finish_op(result, on_complete, cx);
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
        result: Result<Option<OpResult>, WorkbenchError>,
        on_complete: Option<OpCallback>,
        cx: &mut Context<Self>,
    ) {
        self.loading_startup = false;
        let (ok, saved) = match result {
            Ok(Some(outcome)) => {
                self.status = Some(outcome.status);
                self.build = outcome.build;
                self.ascendancies = outcome.ascendancies;
                self.build_revision = self.build_revision.saturating_add(1);
                if outcome.replaces_build {
                    self.build_generation = self.build_generation.saturating_add(1);
                }
                self.error = outcome.startup_error;
                self.notice = outcome.notice;
                if outcome.replaces_build {
                    cx.emit(WorkbenchEvent::BuildReplaced);
                }
                if outcome.saved {
                    cx.emit(WorkbenchEvent::Saved);
                }
                if let Some(evaluated) = outcome.imported {
                    cx.emit(WorkbenchEvent::Imported { evaluated });
                }
                cx.emit(WorkbenchEvent::Updated);
                (true, outcome.saved)
            }
            Ok(None) => (true, false),
            Err(err) => {
                self.notice = None;
                self.error = Some(err.to_string());
                cx.emit(WorkbenchEvent::Updated);
                (false, false)
            }
        };
        if let Some(callback) = on_complete {
            callback(
                OpStatus {
                    ok,
                    saved,
                    revision: self.build_revision,
                },
                cx,
            );
        }
        self.start_next(cx);
    }
}

fn apply_view_state_local(build: &mut BuildView, change: &ViewStateChange) {
    match change {
        ViewStateChange::TreeCamera {
            zoom_level,
            zoom_x,
            zoom_y,
        } => {
            build.view_state.tree_view.zoom_level = *zoom_level;
            build.view_state.tree_view.zoom_x = *zoom_x;
            build.view_state.tree_view.zoom_y = *zoom_y;
        }
        ViewStateChange::TreeSearch { search } => {
            build.view_state.tree_view.search.clone_from(search);
        }
        ViewStateChange::TreeStatDifferences { show } => {
            build.view_state.tree_view.show_stat_differences = *show;
        }
        ViewStateChange::ItemStatDifferences { show } => {
            build.view_state.show_item_stat_differences = *show;
        }
        ViewStateChange::CalcsSkill(calcs) => {
            build.view_state.calcs = calcs.clone();
        }
        ViewStateChange::CalcsSection { .. } => {}
        ViewStateChange::TimelessFinder(finder) => {
            build.view_state.timeless = finder.clone();
        }
    }
}
