//! Per-tool state, switching, and recent documents for [`DesktopApp`].

pub(super) mod atlas;
mod atlas_import;
mod build_open;
mod database;
pub(super) mod game_page;
pub(super) mod history;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod overlay;
mod pages;

use gpui::{AnyElement, App, Context, Window, div, prelude::*};
use pob_core::Game;

use super::{DesktopApp, status};
use crate::dialogs::unsaved_changes::DirtyDocument;
use crate::header::game_metadata::GAMES;
use crate::rail::{ToolId, View, menu::recent_paths};
use crate::tabs::TabId;
use crate::tabs::items::ItemsTab;
use crate::windows::quit::QuitRevision;

impl DesktopApp {
    /// Active top-level workspace tool in this window. `None` while the database or the page
    /// of the overlay shows.
    #[must_use]
    pub const fn active_tool(&self) -> Option<ToolId> {
        self.view.tool()
    }

    /// Whether `tool`'s home page is currently open.
    #[must_use]
    pub const fn is_tool_home_open(&self, tool: ToolId) -> bool {
        match tool {
            ToolId::Builds => self.is_builds_home_open(),
            ToolId::Atlas => self.atlas.is_home_open(),
        }
    }

    /// Whether the document of `tool` of the active game has unsaved work (controls the rail dot).
    #[must_use]
    pub fn is_tool_dirty(&self, tool: ToolId, cx: &App) -> bool {
        match tool {
            ToolId::Builds => self.session.read(cx).has_unsaved_work(),
            ToolId::Atlas => self.atlas.is_dirty(cx),
        }
    }

    /// Whether the open build or atlas tree of `game` has unsaved work. The game does not have to
    /// be active.
    #[must_use]
    pub fn has_unsaved_work_in(&self, game: Game, cx: &App) -> bool {
        ToolId::ALL
            .into_iter()
            .any(|tool| self.dirty_document(tool, game, cx).is_some())
    }

    /// Whether any open document of either game has unsaved work.
    pub(super) fn has_any_unsaved_work(&self, cx: &App) -> bool {
        GAMES
            .into_iter()
            .any(|game| self.has_unsaved_work_in(game, cx))
    }

    /// Combined revision of every open document of this window for quit-approval invalidation.
    pub(crate) fn quit_revision(&self, cx: &App) -> QuitRevision {
        QuitRevision {
            builds: self.session.read(cx).quit_revision(),
            atlas: self.atlas.quit_revision(cx),
        }
    }

    /// The open document of `tool` and `game`, when it has unsaved work.
    pub(super) fn dirty_document(
        &self,
        tool: ToolId,
        game: Game,
        cx: &App,
    ) -> Option<DirtyDocument> {
        if tool == ToolId::Atlas {
            return self.atlas.dirty_document(game, cx);
        }
        let session = self.session.read(cx);
        let name = if session.active_game() == game {
            if !session.has_unsaved_work() {
                return None;
            }
            session
                .build()
                .and_then(|build| build.session.active_build_name.clone())
        } else {
            session
                .kept_build()
                .filter(|kept| kept.has_unsaved_work)?
                .name
        };
        Some(DirtyDocument { game, tool, name })
    }

    /// Shows `view`. The Gear page stops its background work while another page hides it.
    pub(super) fn set_view(&mut self, view: View, cx: &mut Context<Self>) {
        self.close_node_popups(cx);
        self.view = view;
        if view != View::Tool(ToolId::Builds) && self.active_tab == Some(TabId::Items) {
            self.items.update(cx, ItemsTab::leave);
        }
        if view != View::Database
            && let Some(page) = &self.database_page
        {
            page.update(cx, |page, _| page.leave());
        }
    }

    /// Switches to `tool`, preserving every tool's open document, undo history, and home state.
    pub fn select_tool(&mut self, tool: ToolId, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_tool() != Some(tool) {
            self.set_view(View::Tool(tool), cx);
            if tool == ToolId::Atlas {
                self.reload_atlas_home(cx);
            }
            self.focus_shown_page(window, cx);
        }
    }

    /// Gives the focus to the page that shows now, and names the window after it.
    fn focus_shown_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.has_open_modal(cx) {
            let target = self.default_focus_handle(cx);
            self.tab_focus = Some(target.clone());
            window.focus(&target, cx);
        }
        self.sync_window_title(window, cx);
        cx.notify();
    }

    /// Switches to `tool` and opens its home page.
    pub fn open_tool_home(&mut self, tool: ToolId, window: &mut Window, cx: &mut Context<Self>) {
        match tool {
            ToolId::Builds => self.open_builds_home(None, window, cx),
            ToolId::Atlas => self.open_atlas_home(None, window, cx),
        }
    }

    /// Opens the home page of the currently active tool (`Mod+O` / `File > Open…`), or the library
    /// of the builds from a page without a document.
    pub(super) fn open_active_tool_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_tool_home(self.active_tool().unwrap_or_default(), window, cx);
    }

    /// Starts a new document for `tool` (`Mod+N` semantics of that tool).
    pub(crate) fn new_document_for_tool(
        &mut self,
        tool: ToolId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match tool {
            ToolId::Builds => {
                self.select_tool(ToolId::Builds, window, cx);
                self.close_builds_home(cx);
                self.request_new_build(cx);
            }
            ToolId::Atlas => {
                self.select_tool(ToolId::Atlas, window, cx);
                self.request_new_atlas_tree(window, cx);
            }
        }
    }

    /// Up to 3 most recently modified saved builds from the library for the Builds rail menu.
    pub(crate) fn recent_build_paths(&self, cx: &App) -> Vec<String> {
        let Ok(list) = self
            .session
            .read(cx)
            .build_session()
            .library()
            .list_saved_builds()
        else {
            return Vec::new();
        };
        recent_paths(
            list.builds
                .iter()
                .map(|build| (build.path.as_str(), build.modified)),
        )
    }

    /// Opens a recent build picked from the Builds rail context menu, guarding unsaved changes.
    pub(crate) fn open_recent_build(
        &mut self,
        path: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_tool(ToolId::Builds, window, cx);
        self.close_builds_home(cx);
        self.request_load_saved(path, window, cx);
    }

    /// Renders the active tool area beside the rail.
    pub(super) fn render_active_tool(&self, cx: &Context<Self>) -> AnyElement {
        match self.view {
            View::Tool(ToolId::Builds) => div()
                .flex()
                .flex_1()
                .flex_col()
                .min_w_0()
                .min_h_0()
                .child(if let Some((home, _)) = &self.builds_home {
                    // An import or a comparison that fails leaves the page open.
                    div()
                        .flex()
                        .flex_1()
                        .flex_col()
                        .min_w_0()
                        .min_h_0()
                        .children(status::render_error(&self.session, cx))
                        .child(home.clone())
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_1()
                        .min_h_0()
                        .child(self.sidebar.clone())
                        .child(
                            div()
                                .flex()
                                .flex_1()
                                .flex_col()
                                .min_w_0()
                                .min_h_0()
                                .children(status::render_error(&self.session, cx))
                                .child(self.render_active_tab(cx)),
                        )
                        .into_any_element()
                })
                .into_any_element(),
            View::Tool(ToolId::Atlas) => self.render_atlas_tool(cx),
            View::Database => div()
                .flex()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .children(self.database_page.clone())
                .into_any_element(),
            View::Overlay => {
                let page = div().flex().flex_1().min_w_0().min_h_0();
                #[cfg(any(target_os = "macos", target_os = "windows"))]
                let page = page.children(self.overlay_page.clone());
                page.into_any_element()
            }
        }
    }
}
