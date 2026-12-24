//! Per-tool state, switching, and recent documents for [`DesktopApp`].

pub(super) mod atlas;
mod atlas_import;
mod build_open;
pub(super) mod game_page;
mod pages;

use gpui::{AnyElement, App, Context, Window, div, prelude::*};
use pob_core::Game;

use super::{DesktopApp, status};
use crate::dialogs::unsaved_changes::DirtyDocument;
use crate::header::game_metadata::GAMES;
use crate::rail::{ToolId, menu::recent_paths};
use crate::tabs::craft::{ChooseBase, CraftTab};
use crate::windows::quit::QuitRevision;

impl DesktopApp {
    /// Active top-level workspace tool in this window.
    #[must_use]
    pub const fn active_tool(&self) -> ToolId {
        self.active_tool
    }

    /// Whether `tool`'s home page is currently open.
    #[must_use]
    pub const fn is_tool_home_open(&self, tool: ToolId) -> bool {
        match tool {
            ToolId::Builds => self.is_builds_home_open(),
            ToolId::Atlas => self.atlas.is_home_open(),
            ToolId::Crafting => false,
        }
    }

    /// Whether the document of `tool` of the active game has unsaved work (controls the rail dot).
    #[must_use]
    pub fn is_tool_dirty(&self, tool: ToolId, cx: &App) -> bool {
        match tool {
            ToolId::Builds => self.session.read(cx).has_unsaved_work(),
            ToolId::Atlas => self.atlas.is_dirty(cx),
            ToolId::Crafting => false,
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
        match tool {
            ToolId::Builds => {}
            ToolId::Atlas => return self.atlas.dirty_document(game, cx),
            ToolId::Crafting => return None,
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

    /// Switches to `tool`, preserving every tool's open document, undo history, and home state.
    pub fn select_tool(&mut self, tool: ToolId, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_tool != tool {
            self.active_tool = tool;
            match tool {
                ToolId::Builds => {}
                ToolId::Atlas => self.reload_atlas_home(cx),
                ToolId::Crafting => self.craft.update(cx, CraftTab::open),
            }
            if !self.has_open_modal(cx) {
                let target = self.default_focus_handle(cx);
                self.tab_focus = Some(target.clone());
                window.focus(&target, cx);
            }
            self.sync_window_title(window, cx);
            cx.notify();
        }
    }

    /// Switches to `tool` and opens its home page. The Crafting tool has none and opens the base
    /// picker.
    pub fn open_tool_home(&mut self, tool: ToolId, window: &mut Window, cx: &mut Context<Self>) {
        match tool {
            ToolId::Builds => self.open_builds_home(None, window, cx),
            ToolId::Atlas => self.open_atlas_home(None, window, cx),
            ToolId::Crafting => {
                self.select_tool(ToolId::Crafting, window, cx);
                self.craft
                    .update(cx, |craft, cx| craft.choose_base(&ChooseBase, window, cx));
            }
        }
    }

    /// Opens the home page of the currently active tool (`Mod+O` / `File > Open…`).
    pub(super) fn open_active_tool_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_tool_home(self.active_tool, window, cx);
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
            ToolId::Crafting => self.open_tool_home(ToolId::Crafting, window, cx),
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

    /// Renders the active tool area beside the page rail.
    pub(super) fn render_active_tool(&self, cx: &Context<Self>) -> AnyElement {
        match self.active_tool {
            ToolId::Builds => div()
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
                        .child(status::render_banners(&self.session, cx))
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
                                .child(status::render_banners(&self.session, cx))
                                .child(self.render_active_tab(cx)),
                        )
                        .into_any_element()
                })
                .into_any_element(),
            ToolId::Atlas => self.render_atlas_tool(cx),
            ToolId::Crafting => div()
                .flex()
                .flex_1()
                .flex_col()
                .min_w_0()
                .min_h_0()
                .child(status::render_banners(&self.session, cx))
                .child(div().flex_1().min_h_0().child(self.craft.clone()))
                .into_any_element(),
        }
    }
}
