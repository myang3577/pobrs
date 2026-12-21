//! Per-tool state, switching, rail actions, and recent documents for [`DesktopApp`].

pub(super) mod atlas;
mod atlas_import;

use gpui::{AnyElement, App, Context, Window, div, prelude::*};

use super::guard::PendingGuard;
use super::{DesktopApp, status};
use crate::actions::{SelectAtlasTool, SelectBuildsTool};
use crate::dialogs::unsaved_changes::DirtyDocument;
use crate::rail::{ToolId, menu::recent_paths};
use crate::widgets::input::key_repeat;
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
        }
    }

    /// Whether `tool` currently has unsaved work (controls the rail dot and close guard).
    #[must_use]
    pub fn is_tool_dirty(&self, tool: ToolId, cx: &App) -> bool {
        match tool {
            ToolId::Builds => self.session.read(cx).has_unsaved_work(),
            ToolId::Atlas => self.atlas.is_dirty(cx),
        }
    }

    /// Whether any tool in this window has unsaved work.
    pub(super) fn has_any_unsaved_work(&self, cx: &App) -> bool {
        ToolId::ALL
            .into_iter()
            .any(|tool| self.is_tool_dirty(tool, cx))
    }

    /// Combined revision of every tool in this window for quit-approval invalidation.
    pub(crate) fn quit_revision(&self, cx: &App) -> QuitRevision {
        QuitRevision {
            builds: self.session.read(cx).quit_revision(),
            atlas: self.atlas.quit_revision(cx),
        }
    }

    /// Dirty documents of `tools` to list in the unsaved-changes prompt.
    pub(super) fn dirty_documents(&self, tools: &[ToolId], cx: &App) -> Vec<DirtyDocument> {
        let mut dirty = Vec::new();
        if tools.contains(&ToolId::Builds) && self.session.read(cx).has_unsaved_work() {
            let name = self
                .session
                .read(cx)
                .build()
                .and_then(|build| build.session.active_build_name.clone());
            dirty.push(DirtyDocument {
                tool: ToolId::Builds,
                name,
            });
        }
        if tools.contains(&ToolId::Atlas)
            && let Some(doc) = self.atlas.dirty_document(cx)
        {
            dirty.push(doc);
        }
        dirty
    }

    /// Switches to `tool`, preserving every tool's open document, undo history, and home state.
    pub fn select_tool(&mut self, tool: ToolId, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_tool != tool {
            self.active_tool = tool;
            if tool == ToolId::Atlas {
                self.reload_atlas_home(cx);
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

    /// Handles a left click on `tool` in the tool rail.
    ///
    /// Clicking an inactive tool switches to it. Clicking the active tool opens its home page, or
    /// returns to its open document when home is already shown and a document is open.
    pub fn click_rail_tool(&mut self, tool: ToolId, window: &mut Window, cx: &mut Context<Self>) {
        if self.has_open_modal(cx) {
            return;
        }
        if tool != self.active_tool {
            self.select_tool(tool, window, cx);
            return;
        }
        match tool {
            ToolId::Builds => {
                if self.is_builds_home_open() {
                    if self.session.read(cx).build().is_some() {
                        self.close_builds_home(cx);
                    }
                } else {
                    self.open_builds_home(None, window, cx);
                }
            }
            ToolId::Atlas => {
                if self.atlas.home.is_some() {
                    self.close_atlas_home(cx);
                } else {
                    self.open_atlas_home(None, window, cx);
                }
            }
        }
    }

    /// Switches to `tool` and opens its home page.
    pub fn open_tool_home(&mut self, tool: ToolId, window: &mut Window, cx: &mut Context<Self>) {
        match tool {
            ToolId::Builds => self.open_builds_home(None, window, cx),
            ToolId::Atlas => self.open_atlas_home(None, window, cx),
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
        self.commit_party_draft(cx);
        if self.session.read(cx).has_unsaved_work() {
            self.pending_guard = Some(PendingGuard::LoadSaved(path));
            cx.notify();
            return;
        }
        self.load_guarded_build(path, window, cx);
    }

    pub(super) fn handle_select_builds_tool(
        &mut self,
        _: &SelectBuildsTool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.has_open_modal(cx) && !key_repeat::is_repeat(cx) {
            self.select_tool(ToolId::Builds, window, cx);
        }
    }

    pub(super) fn handle_select_atlas_tool(
        &mut self,
        _: &SelectAtlasTool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.has_open_modal(cx) && !key_repeat::is_repeat(cx) {
            self.select_tool(ToolId::Atlas, window, cx);
        }
    }

    /// Renders the active tool area (header + body) beside the tool rail.
    pub(super) fn render_active_tool(&self, cx: &Context<Self>) -> AnyElement {
        match self.active_tool {
            ToolId::Builds => div()
                .flex()
                .flex_1()
                .flex_col()
                .min_w_0()
                .min_h_0()
                .child(self.header.clone())
                .child(if let Some((home, _)) = &self.builds_home {
                    home.clone().into_any_element()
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
        }
    }
}
