//! The compared builds of the Compare tab. They load again after each change of the active build,
//! because the diff of the shown build is relative to it. Commands that change the compared builds
//! run one after another on the background executor, so the last result shows.

use std::collections::VecDeque;

use gpui::{Context, Entity, EventEmitter, Subscription, Task};
use pob_build::BuildDiff;
use pob_session::edit::sets::compare::{CompareView, ComparedEdit};
use pob_session::{BuildView, SessionError, Workbench};

use crate::session::SessionController;

type Command = Box<dyn FnOnce(&Workbench) -> Result<CompareView, SessionError> + Send>;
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
    view: Option<CompareView>,
    error: Option<String>,
    revision: u64,
    shown: bool,
    loaded_revision: Option<u64>,
    queue: VecDeque<Pending>,
    task: Option<Task<()>>,
    _subscription: Subscription,
}

impl EventEmitter<ComparedBuildsChanged> for ComparedBuilds {}

impl ComparedBuilds {
    /// The compared builds of the workbench of `session`. They load once the tab shows.
    pub fn new(session: Entity<SessionController>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.observe(&session, |this, _, cx| this.sync(cx));
        Self {
            session,
            view: None,
            error: None,
            revision: 0,
            shown: false,
            loaded_revision: None,
            queue: VecDeque::new(),
            task: None,
            _subscription: subscription,
        }
    }

    /// The session of the active build.
    #[must_use]
    pub const fn session(&self) -> &Entity<SessionController> {
        &self.session
    }

    /// Names of the compared builds, in the order of the "Compare with" list.
    #[must_use]
    pub fn labels(&self) -> &[String] {
        self.view.as_ref().map_or(&[], |view| &view.labels)
    }

    /// 0-based position of the shown build.
    #[must_use]
    pub fn active(&self) -> Option<usize> {
        self.view.as_ref().and_then(|view| view.active)
    }

    /// The name of the shown build.
    #[must_use]
    pub fn active_label(&self) -> Option<&str> {
        let index = self.active()?;
        self.labels().get(index).map(String::as_str)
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
        let revision = self.session.read(cx).build_revision();
        if self.shown && self.loaded_revision != Some(revision) {
            self.loaded_revision = Some(revision);
            self.run(Workbench::compare_view, cx);
        }
    }

    /// Runs a command that changes the compared builds and shows its result.
    pub fn run(
        &mut self,
        command: impl FnOnce(&Workbench) -> Result<CompareView, SessionError> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        self.enqueue(Box::new(command), None, cx);
    }

    /// Runs a command like [`Self::run`] and calls `done` with its result. A failure shows no
    /// error banner: `done` gets the message.
    pub fn run_then(
        &mut self,
        command: impl FnOnce(&Workbench) -> Result<CompareView, SessionError> + Send + 'static,
        done: impl FnOnce(Result<(), String>, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.enqueue(Box::new(command), Some(Box::new(done)), cx);
    }

    /// Applies an edit to the shown build.
    pub fn edit(&mut self, edit: ComparedEdit, cx: &mut Context<Self>) {
        if let Some(index) = self.active() {
            self.run(
                move |workbench| workbench.edit_compared_build(index, edit),
                cx,
            );
        }
    }

    /// Shows the compared build at `index`.
    pub fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        self.run(move |workbench| workbench.select_compared_build(index), cx);
    }

    /// Removes the shown build.
    pub fn remove_shown(&mut self, cx: &mut Context<Self>) {
        if let Some(index) = self.active() {
            self.run(move |workbench| workbench.remove_compared_build(index), cx);
        }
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
