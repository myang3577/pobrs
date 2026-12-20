//! Per-tool state, switching, rail actions, and recent documents for [`DesktopApp`].

use gpui::{AnyElement, App, Context, Window, div, prelude::*};

use super::guard::PendingGuard;
use super::{DesktopApp, status};
use crate::actions::{SelectAtlasTool, SelectBuildsTool};
use crate::dialogs::unsaved_changes::DirtyDocument;
use crate::rail::{ToolId, atlas_placeholder::AtlasTool, menu::recent_build_paths};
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
            ToolId::Atlas => self.atlas.has_unsaved_work(),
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
            atlas: self.atlas.quit_revision(),
        }
    }

    /// Dirty documents to list in the unsaved-changes prompt.
    ///
    /// Window-wide guards (window close, app quit) inspect every tool; Builds-only guards inspect
    /// only the active build.
    pub(super) fn dirty_documents(&self, window_wide: bool, cx: &App) -> Vec<DirtyDocument> {
        let mut dirty = Vec::new();
        if self.session.read(cx).has_unsaved_work() {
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
        if window_wide && let Some(doc) = self.atlas.dirty_document() {
            dirty.push(doc);
        }
        dirty
    }

    /// Switches to `tool`, preserving every tool's open document, undo history, and home state.
    pub fn select_tool(&mut self, tool: ToolId, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_tool != tool {
            self.active_tool = tool;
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
                self.atlas.toggle_home();
                cx.notify();
            }
        }
    }

    /// Switches to `tool` and opens its home page.
    pub fn open_tool_home(&mut self, tool: ToolId, window: &mut Window, cx: &mut Context<Self>) {
        self.active_tool = tool;
        match tool {
            ToolId::Builds => self.open_builds_home(None, window, cx),
            ToolId::Atlas => {
                self.atlas.open_home();
                if !self.has_open_modal(cx) {
                    let target = self.default_focus_handle(cx);
                    self.tab_focus = Some(target.clone());
                    window.focus(&target, cx);
                }
            }
        }
        self.sync_window_title(window, cx);
        cx.notify();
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
            ToolId::Atlas => {}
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
        recent_build_paths(&list.builds)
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
            ToolId::Atlas => AtlasTool::render(cx),
        }
    }

    /// Installs a test-only Atlas document and refreshes the window title.
    #[cfg(test)]
    pub(crate) fn set_test_atlas_doc(
        &mut self,
        name: Option<String>,
        dirty: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.atlas.set_test_doc(name, dirty);
        self.sync_window_title(window, cx);
        cx.notify();
    }

    /// Marks the test-only Atlas document dirty and refreshes the window title.
    #[cfg(test)]
    pub(crate) fn mark_test_atlas_dirty(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.atlas.mark_test_dirty();
        self.sync_window_title(window, cx);
        cx.notify();
    }

    /// Number of guard saves performed on the test-only Atlas document.
    #[cfg(test)]
    #[must_use]
    pub(crate) const fn test_atlas_save_count(&self) -> usize {
        self.atlas.test_save_count()
    }
}
