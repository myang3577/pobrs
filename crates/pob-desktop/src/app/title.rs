//! The window title: the build name and the session ID of the window, so that the user can tell
//! which window an agent means.

use gpui::{App, SystemWindowTabController, Window};

use super::DesktopApp;
use crate::header::game_metadata::display_build_name;
use crate::session::SessionController;

impl DesktopApp {
    /// Sets the window title and its tab label when the build name changed.
    pub(super) fn sync_window_title(&mut self, window: &mut Window, cx: &mut App) {
        let title = window_title(self.session.read(cx));
        if title != self.window_title {
            window.set_window_title(&title);
            // GPUI does not pass a new window title to the tabs that the app draws.
            let id = window.window_handle().window_id();
            SystemWindowTabController::update_tab_title(cx, id, title.clone().into());
            self.window_title = title;
        }
    }
}

/// `pobrs — <build name> (w1)`, or `pobrs (w1)` when the build has no saved name.
fn window_title(controller: &SessionController) -> String {
    let id = controller.build_session().id();
    match controller
        .build()
        .and_then(|build| build.session.active_build_name.as_deref())
    {
        Some(name) => format!("pobrs — {} ({id})", display_build_name(name)),
        None => format!("pobrs ({id})"),
    }
}
