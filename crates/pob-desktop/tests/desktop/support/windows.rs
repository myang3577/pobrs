//! One open window of the app, for the tests of many windows and of the quit prompts.

use gpui::{AnyWindowHandle, Entity, TestAppContext, VisualTestContext};
use pob_desktop::{DesktopApp, SessionController};

/// One open window of the app.
pub(crate) struct AppWindow {
    pub(crate) app: Entity<DesktopApp>,
    pub(crate) session: Entity<SessionController>,
    pub(crate) cx: &'static mut VisualTestContext,
}

impl AppWindow {
    /// The window `window`, or `None` when it is not a window of the app.
    pub(crate) fn of(window: AnyWindowHandle, cx: &TestAppContext) -> Option<Self> {
        let cx = VisualTestContext::from_window(window, cx).into_mut();
        let app = window.downcast::<DesktopApp>()?.root(cx).ok()?;
        let session = app.read_with(cx, |app, _| app.session().clone());
        Some(Self { app, session, cx })
    }

    pub(crate) fn handle(&mut self) -> AnyWindowHandle {
        self.cx.update(|window, _| window.window_handle())
    }

    /// Gives the build the notes `notes`, so it has unsaved changes.
    pub(crate) fn make_dirty(&mut self, notes: &str) {
        let notes = notes.to_owned();
        self.session.update(self.cx, |session, cx| {
            session.run_edit(move |session| session.update_notes(notes), cx);
        });
        self.cx.run_until_parked();
    }

    /// Whether the window shows the unsaved-changes prompt.
    pub(crate) fn prompt_open(&mut self) -> bool {
        self.app
            .read_with(self.cx, |app, _| app.is_unsaved_prompt_open())
    }
}
