//! The compared builds of the Compare tab. They load again after each change of the active build,
//! because the diff of the shown build is relative to it. Commands that change the compared builds
//! run one after another on the background executor, so the last result shows.
//!
//! Without a build that the user added, the tab shows the build as it was at the pin of the stats
//! list.

use std::collections::VecDeque;
use std::sync::Arc;

use gpui::{App, Context, Entity, EventEmitter, Subscription, Task};
use pob_build::{BuildDiff, ComparedBuildRow};
use pob_core::build_xml::BuildDocument;
use pob_session::edit::sets::compare::{CompareView, ComparedEdit};
use pob_session::{BuildSession, BuildView, SessionError};

use crate::session::SessionController;
use crate::sidebar::SidebarPanel;

type Command = Box<dyn FnOnce(&BuildSession) -> Result<CompareView, SessionError> + Send>;
type Done = Box<dyn FnOnce(Result<(), String>, &mut Context<ComparedBuilds>)>;

/// A command that waits for the commands before it.
struct Pending {
    command: Command,
    done: Option<Done>,
}

/// Emitted after a new result of the compared builds shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComparedBuildsChanged;

/// The compared builds and the calculated view of the one that the Compare tab shows.
pub struct ComparedBuilds {
    session: Entity<SessionController>,
    /// Keeps the pinned build.
    sidebar: Entity<SidebarPanel>,
    view: Option<CompareView>,
    error: Option<String>,
    revision: u64,
    shown: bool,
    /// The revision of the active build and the pinned build of the last load.
    loaded: Option<(u64, Option<Arc<BuildDocument>>)>,
    queue: VecDeque<Pending>,
    task: Option<Task<()>>,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<ComparedBuildsChanged> for ComparedBuilds {}

impl ComparedBuilds {
    /// The compared builds of the build session of `session`. They load once the tab shows.
    /// `sidebar` keeps the pinned build.
    pub fn new(
        session: Entity<SessionController>,
        sidebar: Entity<SidebarPanel>,
        cx: &mut Context<Self>,
    ) -> Self {
        // The stats list pins a new build after the session changes, and then notifies.
        let subscriptions = [
            cx.observe(&session, |this, _, cx| this.sync(cx)),
            cx.observe(&sidebar, |this, _, cx| this.sync(cx)),
        ];
        Self {
            session,
            sidebar,
            view: None,
            error: None,
            revision: 0,
            shown: false,
            loaded: None,
            queue: VecDeque::new(),
            task: None,
            _subscriptions: subscriptions,
        }
    }

    /// The session of the active build.
    #[must_use]
    pub const fn session(&self) -> &Entity<SessionController> {
        &self.session
    }

    /// The compared builds in the order in which they came. The pinned build is one of them after
    /// it showed.
    #[must_use]
    pub fn rows(&self) -> &[ComparedBuildRow] {
        self.view.as_ref().map_or(&[], |view| &view.rows)
    }

    /// 0-based position of the shown build.
    #[must_use]
    pub fn active(&self) -> Option<usize> {
        self.view.as_ref().and_then(|view| view.active)
    }

    /// The row of the shown build.
    #[must_use]
    pub fn active_row(&self) -> Option<&ComparedBuildRow> {
        self.rows().get(self.active()?)
    }

    /// The name of the shown build.
    #[must_use]
    pub fn active_label(&self) -> Option<&str> {
        self.active_row().map(|row| row.label.as_str())
    }

    /// Whether the shown build is the pinned build.
    #[must_use]
    pub fn shows_pin(&self) -> bool {
        self.active_row().is_some_and(|row| row.is_pinned)
    }

    /// The name of the active build beside the shown build: the pinned build is the same build at
    /// another time.
    #[must_use]
    pub fn primary_label(&self, cx: &App) -> String {
        if self.shows_pin() {
            return "Now".to_owned();
        }
        self.session
            .read(cx)
            .build()
            .map_or_default(pob_session::views::compare::primary_label)
    }

    /// The build as it was at the pin.
    #[must_use]
    pub fn pin<'a>(&self, cx: &'a App) -> Option<&'a Arc<BuildDocument>> {
        self.sidebar.read(cx).pinned_build(cx)
    }

    /// The shown build.
    #[must_use]
    pub fn compared(&self) -> Option<&BuildView> {
        self.view.as_ref().and_then(|view| view.build.as_ref())
    }

    /// What the shown build changes relative to the active build, without stats.
    #[must_use]
    pub fn diff(&self) -> Option<&BuildDiff> {
        self.view.as_ref().and_then(|view| view.diff.as_ref())
    }

    /// Message of the last failed command.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Bumped on each new result, so that views can cache what they compute from it.
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// Whether a command runs or waits.
    #[must_use]
    pub fn is_busy(&self) -> bool {
        self.task.is_some() || !self.queue.is_empty()
    }

    /// Sets whether the Compare tab shows. A shown tab loads the builds when the active build
    /// changed since the last load.
    pub fn set_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.shown = shown;
        self.sync(cx);
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        if !self.shown {
            return;
        }
        let state = (
            self.session.read(cx).build_revision(),
            self.pin(cx).cloned(),
        );
        let is_loaded = self.loaded.as_ref().is_some_and(|(revision, pin)| {
            *revision == state.0
                && pin.as_ref().map(Arc::as_ptr) == state.1.as_ref().map(Arc::as_ptr)
        });
        if is_loaded {
            return;
        }
        let pin = state.1.clone();
        self.loaded = Some(state);
        self.run(
            move |session| match &pin {
                Some(pin) => session.compare_view_with_pin(pin),
                None => session.compare_view(),
            },
            cx,
        );
    }

    /// Runs a command that changes the compared builds and shows its result.
    pub fn run(
        &mut self,
        command: impl FnOnce(&BuildSession) -> Result<CompareView, SessionError> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        self.enqueue(Box::new(command), None, cx);
    }

    /// Runs a command like [`Self::run`] and calls `done` with its result. A failure shows no
    /// error banner: `done` gets the message.
    pub fn run_then(
        &mut self,
        command: impl FnOnce(&BuildSession) -> Result<CompareView, SessionError> + Send + 'static,
        done: impl FnOnce(Result<(), String>, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.enqueue(Box::new(command), Some(Box::new(done)), cx);
    }

    /// Applies an edit to the shown build.
    pub fn edit(&mut self, edit: ComparedEdit, cx: &mut Context<Self>) {
        if let Some(index) = self.active() {
            self.run(move |session| session.edit_compared_build(index, edit), cx);
        }
    }

    /// Shows the compared build at `index`.
    pub fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        self.run(move |session| session.select_compared_build(index), cx);
    }

    /// Shows the pinned build.
    pub fn select_pin(&mut self, cx: &mut Context<Self>) {
        if let Some(pin) = self.pin(cx).cloned() {
            self.run(move |session| session.show_pinned_build(&pin), cx);
        }
    }

    /// Removes the compared build at `index`. The pinned build shows after the last one.
    pub fn remove(&mut self, index: usize, cx: &mut Context<Self>) {
        let pin = self.pin(cx).cloned();
        self.run(
            move |session| {
                let view = session.remove_compared_build(index)?;
                match pin.filter(|_| view.active.is_none()) {
                    Some(pin) => session.show_pinned_build(&pin),
                    None => Ok(view),
                }
            },
            cx,
        );
    }

    fn enqueue(&mut self, command: Command, done: Option<Done>, cx: &mut Context<Self>) {
        self.queue.push_back(Pending { command, done });
        self.run_next(cx);
    }

    fn run_next(&mut self, cx: &mut Context<Self>) {
        if self.task.is_some() {
            return;
        }
        let Some(Pending { command, done }) = self.queue.pop_front() else {
            return;
        };
        let work = self.session.read(cx).query(command, cx);
        self.task = Some(cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                this.task = None;
                let outcome = match result {
                    Ok(view) => {
                        this.view = Some(view);
                        this.error = None;
                        this.revision += 1;
                        Ok(())
                    }
                    Err(err) => Err(err.to_string()),
                };
                match done {
                    Some(done) => done(outcome, cx),
                    None => this.error = outcome.err(),
                }
                cx.emit(ComparedBuildsChanged);
                cx.notify();
                this.run_next(cx);
            });
        }));
    }
}
