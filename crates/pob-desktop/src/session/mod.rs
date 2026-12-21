//! GPUI entity owning a [`pob_session::BuildSession`] and serializing background work.
//!
//! Tabs read cached view models synchronously, dispatch edits through
//! [`SessionController::run_edit`] or [`SessionController::run_action`], and run read-only work
//! through [`SessionController::query`].

mod activity;
mod cancel;
mod commands;
mod conversion;
mod imports;
mod library;
pub(crate) mod outbox;
mod queue;
mod shared_items;
mod sharing;
mod skills;
mod startup;
mod view_state;

pub use activity::AgentActivityEntry;
pub use skills::OwnedGemPick;
pub use startup::{GameDataLoad, StartupBuild};

use std::collections::VecDeque;

use gpui::{App, Context, EventEmitter, Task};
use pob_core::Game;
use pob_session::settings::DesktopStatus;
use pob_session::{BuildSession, BuildView, SessionError};

pub(crate) use cancel::CancelableTask;
use commands::read_ascendancies;
use conversion::ConversionPrompt;
pub(crate) use queue::BuildQuitRevision;
use queue::{OpCallback, OpOutput, OpResult, PendingOp};
pub use shared_items::SharedItemList;

use crate::windows::crash;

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

/// Result returned by a queued [`SessionController::run_action`] operation.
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

/// How a queued edit of [`SessionController::run_edit_then`] ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditOutcome {
    /// The edit ran, and the session caches its views.
    Applied,
    /// The edit failed with this message. The controller shows no error banner for it.
    Failed(String),
    /// The controller dropped the edit because another build replaced the edited build first.
    Dropped,
}

/// Events emitted by [`SessionController`] after background state updates complete.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionEvent {
    /// View models or status changed.
    Updated,
    /// A new, loaded, or imported build replaced the previous active build.
    BuildReplaced,
    /// The active build was saved.
    Saved,
    /// The user folder changed. Views of its saved builds, shared items, and shared item sets read
    /// them again, because the IDs and paths of the old folder can name other entries in it.
    LibraryChanged,
    /// The build that the session opened at startup did not load. The window returns to the
    /// build list with [`SessionController::take_failed_load`].
    LoadFailed,
    /// An import replaced the active build. `evaluated` tells whether it was calculated.
    Imported {
        /// Whether game data calculated the imported build.
        evaluated: bool,
    },
}

/// Where the active build came from. An imported build without a saved name exists nowhere else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BuildSource {
    /// A new build, a loaded build, or the build of a game switch.
    NewOrLoaded,
    /// An import.
    Imported,
}

/// Central GPUI state entity for `pob-desktop`.
pub struct SessionController {
    session: BuildSession,
    status: Option<DesktopStatus>,
    build: Option<BuildView>,
    ascendancies: Vec<AscendancyEntry>,
    build_revision: u64,
    /// The build edits submitted so far, so that an edit still in the queue changes the
    /// [`BuildQuitRevision`].
    queued_edits: u64,
    build_generation: u64,
    /// The build replacement count of the session when the controller last read it. An agent can
    /// replace the build, so a new count means a replaced build. Queued operations are for the
    /// build of this count.
    session_generation: u64,
    source: BuildSource,
    error: Option<String>,
    notice: Option<String>,
    /// Why the last build that the session opened did not load, until the window shows it.
    failed_load: Option<String>,
    /// In-memory log of agent changes to this window's build, newest first.
    agent_activity: Vec<AgentActivityEntry>,
    queue: VecDeque<PendingOp>,
    running: bool,
    running_edit: bool,
    loading_startup: bool,
    /// The saves of the active build that wait or run.
    pending_saves: usize,
    active_task: Option<Task<()>>,
    /// The open that waits for the user to convert its build to the live game version.
    conversion: Option<ConversionPrompt>,
}

impl EventEmitter<SessionEvent> for SessionController {}

impl SessionController {
    /// Creates a controller wrapping the window session `session`. It queues, on the background
    /// executor, the wait for `game_data` and the opening of the `startup` build.
    #[must_use]
    pub fn new(
        session: BuildSession,
        game_data: GameDataLoad,
        startup: StartupBuild,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut controller = Self::from_session(session);
        controller.load_startup(game_data, startup, cx);
        controller
    }

    /// Creates a controller wrapping an already-prepared `session` without running startup
    /// restores.
    #[must_use]
    pub fn from_session(session: BuildSession) -> Self {
        let status = session.status().ok();
        let active_game = status
            .as_ref()
            .map_or(Game::Poe1, |entry| entry.session_status.active_game);
        let ascendancies = read_ascendancies(&session, active_game);
        let build = session.build_view().ok().flatten();
        let session_generation = status
            .as_ref()
            .map_or(0, |status| status.session_status.build_generation);
        Self {
            session,
            status,
            build,
            ascendancies,
            build_revision: 1,
            queued_edits: 0,
            build_generation: 0,
            session_generation,
            source: BuildSource::NewOrLoaded,
            error: None,
            notice: None,
            failed_load: None,
            agent_activity: Vec::new(),
            queue: VecDeque::new(),
            running: false,
            running_edit: false,
            loading_startup: false,
            pending_saves: 0,
            active_task: None,
            conversion: None,
        }
    }

    /// Underlying thread-safe [`BuildSession`] handle.
    #[must_use]
    pub const fn build_session(&self) -> &BuildSession {
        &self.session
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
            .map_or(Game::Poe1, |status| status.session_status.active_game)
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
            || self.session.is_dirty()
    }

    /// Whether replacing or closing the active build loses work: unsaved changes, or an imported
    /// build without a saved name.
    #[must_use]
    pub fn has_unsaved_work(&self) -> bool {
        let unsaved_import = self.source == BuildSource::Imported
            && self
                .build()
                .is_some_and(|build| build.session.active_build_name.is_none());
        self.is_dirty() || unsaved_import
    }

    /// Whether this session still has only the empty, unmodified startup build (nothing loaded,
    /// imported, or edited).
    #[must_use]
    pub fn is_empty_startup_build(&self) -> bool {
        !self.loading_startup
            && !self.has_unsaved_work()
            && self.source == BuildSource::NewOrLoaded
            && self.build_generation <= 1
            && self.queued_edits == 0
            && self.build().is_some_and(|build| {
                build.session.active_build_name.is_none()
                    && !build.session.can_undo
                    && !build.session.can_redo
            })
            && self.session.status().is_ok_and(|status| {
                status.session_status.build_generation == self.session_generation
            })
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
            .is_some_and(|status| status.session_status.loaded_games.contains(&game))
    }

    /// Sets the error banner message and notifies observers.
    pub fn set_error(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        self.error = Some(message.into());
        self.notice = None;
        cx.notify();
    }

    /// Takes why the last build that the session opened did not load.
    pub const fn take_failed_load(&mut self) -> Option<String> {
        self.failed_load.take()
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
    /// A read that panics fails, and the active window shows the error dialog.
    pub fn query<T: Send + 'static>(
        &self,
        work: impl FnOnce(&BuildSession) -> Result<T, SessionError> + Send + 'static,
        cx: &App,
    ) -> Task<Result<T, SessionError>> {
        let session = self.session.clone();
        let read = cx
            .background_executor()
            .spawn(async move { crash::guard(|| work(&session)) });
        cx.spawn(async move |cx| match read.await {
            Ok(result) => result,
            Err(report) => cx.update(|cx| crash::operation_failed(report, cx)),
        })
    }

    /// Queues a build edit on the background executor and updates cached view models.
    pub fn run_edit(
        &mut self,
        work: impl FnOnce(&BuildSession) -> Result<BuildView, SessionError> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        self.run_edit_with_notice(None, false, work, cx);
    }

    /// Queues a build edit with an optional notice banner and replacement flag.
    pub fn run_edit_with_notice(
        &mut self,
        notice: Option<String>,
        replaces_build: bool,
        work: impl FnOnce(&BuildSession) -> Result<BuildView, SessionError> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        self.enqueue_edit(notice, replaces_build, work, None, cx);
    }

    /// Queues a build edit and calls `on_complete` when it ends, also when the view that queued it
    /// is gone. A failure shows no error banner: `on_complete` gets the message.
    pub fn run_edit_then(
        &mut self,
        work: impl FnOnce(&BuildSession) -> Result<BuildView, SessionError> + Send + 'static,
        on_complete: impl FnOnce(EditOutcome, &mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let callback: OpCallback =
            Box::new(move |status, session, cx| on_complete(status.edit_outcome(), session, cx));
        self.enqueue_edit(None, false, work, Some(callback), cx);
    }

    fn enqueue_edit(
        &mut self,
        notice: Option<String>,
        replaces_build: bool,
        work: impl FnOnce(&BuildSession) -> Result<BuildView, SessionError> + Send + 'static,
        on_complete: Option<OpCallback>,
        cx: &mut Context<Self>,
    ) {
        let expected_generation = (!replaces_build).then_some(self.session_generation);
        let error_banner = on_complete.is_none();
        self.enqueue(
            PendingOp {
                work: Box::new(move |session| {
                    let build = work(session)?;
                    OpOutput::edited(session, build, notice, replaces_build)
                }),
                on_complete,
                clear_error: true,
                error_banner,
                expected_generation,
                build_edit: !replaces_build,
            },
            cx,
        );
    }

    /// Queues a session action on the background executor and refreshes cached status and build.
    pub fn run_action(
        &mut self,
        work: impl FnOnce(&BuildSession) -> Result<ActionOutcome, SessionError> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        self.enqueue(Self::action_op(work, None), cx);
    }

    /// Queues a session action like [`Self::run_action`] and calls `on_complete(ok, cx)` when it
    /// ends. The callback runs inside an update of the controller, so it must not update the
    /// controller.
    pub fn run_action_then(
        &mut self,
        work: impl FnOnce(&BuildSession) -> Result<ActionOutcome, SessionError> + Send + 'static,
        on_complete: impl FnOnce(bool, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let callback: OpCallback = Box::new(move |status, _, cx| on_complete(status.ok, cx));
        self.enqueue(Self::action_op(work, Some(callback)), cx);
    }

    fn action_op(
        work: impl FnOnce(&BuildSession) -> Result<ActionOutcome, SessionError> + Send + 'static,
        on_complete: Option<OpCallback>,
    ) -> PendingOp {
        PendingOp {
            work: Box::new(move |session| OpOutput::action(session, work(session)?)),
            on_complete,
            clear_error: true,
            error_banner: true,
            expected_generation: None,
            build_edit: false,
        }
    }

    /// Queues the wait for the game data, the opening of the `startup` build, and the initial
    /// evaluation.
    fn load_startup(
        &mut self,
        game_data: GameDataLoad,
        startup: StartupBuild,
        cx: &mut Context<Self>,
    ) {
        self.loading_startup = true;
        self.enqueue(
            PendingOp {
                work: Box::new(move |session| {
                    game_data.wait();
                    let reopen_error = match startup {
                        StartupBuild::LastBuild => session.reopen_last_build(),
                        StartupBuild::New => None,
                    };
                    let status = session.status()?;
                    // The first window of a launch also reports an unreadable settings file.
                    let settings_error = (startup == StartupBuild::LastBuild)
                        .then(|| status.settings_error.clone())
                        .flatten();
                    let build = session.build_view()?;
                    let ascendancies =
                        read_ascendancies(session, status.session_status.active_game);
                    Ok(OpOutput::views(OpResult {
                        status,
                        build,
                        ascendancies,
                        notice: None,
                        replaces_build: true,
                        saved: false,
                        imported: None,
                        startup_error: settings_error,
                        load_error: reopen_error,
                    }))
                }),
                on_complete: Some(Box::new(|_, _, cx| cx.notify())),
                clear_error: false,
                error_banner: true,
                expected_generation: None,
                build_edit: false,
            },
            cx,
        );
    }
}
