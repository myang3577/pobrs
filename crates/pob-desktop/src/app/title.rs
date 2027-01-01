//! The window title, which is also the label of the window tab. It names the active tool's
//! document and the session ID of the window, so that the user can tell which window an agent
//! means. Also what holds the shell: a window of the app, or the window over the game.

use gpui::{AnyView, App, Entity, SystemWindowTabController, Window};
use pob_core::Game;
use pob_session::SessionId;

use super::DesktopApp;
use crate::header::current_class_name;
use crate::rail::{Page, ToolId, View};
use crate::session::SessionController;
use crate::sidebar::main_skill::main_skill_name;
use crate::widgets::document_list::rules::name_of;
use crate::windows::window_tabs::WindowTabBar;

/// What holds a shell, with the bar above it.
pub(super) enum Frame {
    /// A window of the app, with the tabs of its window group.
    Window(Entity<WindowTabBar>),
    /// The window of the overlay over the game. The overlay closes it, and it has no title.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    OverGame(AnyView),
}

impl Frame {
    pub(super) const fn is_window(&self) -> bool {
        matches!(self, Self::Window(_))
    }

    /// The bar above the shell.
    pub(super) fn bar(&self) -> AnyView {
        match self {
            Self::Window(tabs) => tabs.clone().into(),
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            Self::OverGame(bar) => bar.clone(),
        }
    }
}

impl DesktopApp {
    /// The title of the window, which names its document and its session.
    #[must_use]
    pub fn window_title(&self) -> &str {
        &self.window_title
    }

    /// Sets the window title and its tab label when the label changed.
    pub(super) fn sync_window_title(&mut self, window: &mut Window, cx: &mut App) {
        let controller = self.session.read(cx);
        let id = controller.build_session().id();
        let title = match self.view {
            View::Tool(ToolId::Builds) => builds_window_title(controller),
            View::Tool(ToolId::Atlas) => {
                let doc = self.atlas.title_label(cx);
                tool_window_label(id, doc.as_deref(), self.atlas.is_dirty(cx))
            }
            View::Database => tool_window_label(id, Some(Page::Database.label()), false),
            View::Overlay => tool_window_label(id, Some(Page::Overlay.label()), false),
        };
        if title == self.window_title {
            return;
        }
        // The system finds the window of the overlay by its own title.
        if self.frame.is_window() {
            window.set_window_title(&title);
            // GPUI does not pass a new window title to the tabs that the app draws.
            let id = window.window_handle().window_id();
            SystemWindowTabController::update_tab_title(cx, id, title.clone().into());
        }
        self.window_title = title;
    }
}

/// The parts of a build that its window label shows.
#[derive(Debug, Clone, Copy)]
struct BuildLabel<'a> {
    game: Game,
    /// The saved build path, for example `folder/My Build`.
    saved_name: Option<&'a str>,
    /// The display name of the main skill, as the sidebar shows it.
    main_skill: Option<&'a str>,
    class: &'a str,
    ascendancy: Option<&'a str>,
    level: u32,
}

fn builds_window_title(controller: &SessionController) -> String {
    let id = controller.build_session().id();
    let dirty = controller.is_dirty();
    let Some(build) = controller.build() else {
        return window_label(id, None, dirty);
    };
    let class = current_class_name(build);
    let label = BuildLabel {
        game: build.game,
        saved_name: build.session.active_build_name.as_deref(),
        main_skill: main_skill_name(build),
        class: &class,
        ascendancy: build.ascend_class_name.as_deref(),
        level: build.level,
    };
    window_label(id, Some(&label), dirty)
}

/// Formats `[• ][<document> · ]<id>` for any tool.
fn tool_window_label(id: SessionId, document: Option<&str>, dirty: bool) -> String {
    let mut label = String::new();
    if dirty {
        label.push_str("• ");
    }
    if let Some(document) = document {
        label.push_str(document);
        label.push_str(" · ");
    }
    label.push_str(&id.to_string());
    label
}

/// The window label of session `id`, for example `• PoE 2 · Spark Stormweaver 90 · w4`:
///
/// - `•` when the build has unsaved changes;
/// - `PoE 2` for a `PoE` 2 build;
/// - the saved build name, else the main skill with the ascendancy (else the class) and the
///   level, else `New <class> build`;
/// - the session ID. Before the window has a build, the label is only the session ID.
fn window_label(id: SessionId, build: Option<&BuildLabel<'_>>, dirty: bool) -> String {
    let document = build.map(|build| {
        let mut doc = String::new();
        if build.game == Game::Poe2 {
            doc.push_str("PoE 2 · ");
        }
        let character = build
            .ascendancy
            .filter(|name| !name.is_empty() && *name != "None")
            .unwrap_or(build.class);
        let name = match (build.saved_name, build.main_skill) {
            (Some(name), _) => name_of(name).to_owned(),
            (None, Some(skill)) => format!("{skill} {character} {}", build.level),
            (None, None) => format!("New {} build", build.class),
        };
        doc.push_str(&name);
        doc
    });
    tool_window_label(id, document.as_deref(), dirty)
}

#[cfg(test)]
#[path = "title_tests.rs"]
mod tests;
