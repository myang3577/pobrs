//! Keyboard action handlers of [`DesktopApp`]: undo, redo, save, save as, the home page of the
//! active tool, close build, and popover dismissal. Every handler waits while a dialog is open,
//! and save, save as, the home page, and close build ignore the repeats of a held key.

use gpui::{Context, Entity, Window};
use rubigo::controls::text_edit;

use super::super::DesktopApp;
use crate::actions::{
    CloseBuild, ConnectAgent, DismissPopover, ImportBuild, OpenBuildList, PinStats, Redo, Save,
    SaveAs, ShareBuild, ToggleSidebar, Undo, in_text_control,
};
use crate::atlas::controller::AtlasController;
use crate::header::HeaderPopover;
use crate::home::document_home::DocumentHome;
use crate::rail::{ToolId, expanded};
use crate::session::SessionController;
use crate::sidebar::SidebarPanel;
use crate::widgets::input::key_repeat;

impl DesktopApp {
    /// Undoes the last edit of the active tool. The Undo menu item also comes here from a text
    /// control, whose own undo it runs instead.
    pub(in crate::app) fn handle_undo(
        &mut self,
        _: &Undo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if in_text_control(window) {
            window.dispatch_action(Box::new(text_edit::Undo), cx);
        } else if !self.has_open_modal(cx) {
            self.undo_document(cx);
        }
    }

    /// Undoes the last edit of the document of the active tool.
    pub(in crate::app) fn undo_document(&self, cx: &mut Context<Self>) {
        match self.active_tool() {
            Some(ToolId::Builds) => self.session.update(cx, SessionController::undo),
            Some(ToolId::Atlas) => self.atlas.controller.update(cx, AtlasController::undo),
            None => {}
        }
    }

    /// Redoes the last undone edit of the active tool, or the text edit as [`Self::handle_undo`]
    /// does.
    pub(in crate::app) fn handle_redo(
        &mut self,
        _: &Redo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if in_text_control(window) {
            window.dispatch_action(Box::new(text_edit::Redo), cx);
        } else if !self.has_open_modal(cx) {
            self.redo_document(cx);
        }
    }

    /// Redoes the last undone edit of the document of the active tool.
    pub(in crate::app) fn redo_document(&self, cx: &mut Context<Self>) {
        match self.active_tool() {
            Some(ToolId::Builds) => self.session.update(cx, SessionController::redo),
            Some(ToolId::Atlas) => self.atlas.controller.update(cx, AtlasController::redo),
            None => {}
        }
    }

    pub(in crate::app) fn handle_save(
        &mut self,
        _: &Save,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.has_open_modal(cx) && !key_repeat::is_repeat(cx) {
            self.save_document(window, cx);
        }
    }

    /// Saves the document of the active tool.
    pub(in crate::app) fn save_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.active_tool() {
            Some(ToolId::Builds) => self.quick_save(window, cx),
            Some(ToolId::Atlas) => self.save_atlas_tree(window, cx),
            None => {}
        }
    }

    /// Saves a named build. An unnamed build opens `Save` (`SaveAsModal`) to name it. A save that
    /// runs takes no second one.
    pub(in crate::app) fn quick_save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.session.read(cx).is_saving() {
            return;
        }
        self.commit_party_draft(cx);
        let Some(is_named) = self
            .session
            .read(cx)
            .build()
            .map(|b| b.session.active_build_name.is_some())
        else {
            return;
        };
        if is_named {
            self.session.update(cx, |session, cx| {
                session.save_active_build(None::<fn(bool, &mut Context<SessionController>)>, cx);
            });
        } else {
            self.open_save_as_dialog(window, cx);
        }
    }

    pub(in crate::app) fn handle_save_as(
        &mut self,
        _: &SaveAs,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.has_open_modal(cx) && !key_repeat::is_repeat(cx) {
            self.save_document_as(window, cx);
        }
    }

    /// Saves the document of the active tool with a new name.
    pub(in crate::app) fn save_document_as(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.active_tool() {
            Some(ToolId::Builds) => {
                if self.session.read(cx).build().is_some() {
                    self.open_save_as_dialog(window, cx);
                }
            }
            Some(ToolId::Atlas) => self.open_atlas_save_as(window, cx),
            None => {}
        }
    }

    pub(in crate::app) fn handle_open_build_list(
        &mut self,
        _: &OpenBuildList,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.has_open_modal(cx) && !key_repeat::is_repeat(cx) {
            self.open_active_tool_home(window, cx);
        }
    }

    /// Collapses or expands the rail of every window and remembers it for the next launch.
    pub(in crate::app) fn handle_toggle_sidebar(
        &mut self,
        _: &ToggleSidebar,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.has_open_modal(cx) || key_repeat::is_repeat(cx) {
            return;
        }
        let expand = !expanded::is_expanded(cx);
        expanded::set_expanded(expand, cx);
        self.remember(move |session| session.remember_rail_expanded(expand), cx);
    }

    pub(in crate::app) fn handle_close_build(
        &mut self,
        _: &CloseBuild,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.has_open_modal(cx)
            && !key_repeat::is_repeat(cx)
            && self.active_tool() == Some(ToolId::Builds)
        {
            self.request_close_build(window, cx);
        }
    }

    /// Closes the open popover or home page. An `Esc` that closes nothing goes on to the window.
    pub(in crate::app) fn handle_dismiss_popover(
        &mut self,
        _: &DismissPopover,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.has_open_modal(cx) {
            return;
        }
        if self
            .header
            .update(cx, |header, cx| header.dismiss_popover(window, cx))
        {
            return;
        }
        match self.active_tool() {
            Some(ToolId::Builds) => {
                if let Some(home) = self.builds_home() {
                    if !cancel_home_form(&home, window, cx) {
                        self.close_builds_home(cx);
                    }
                    return;
                }
                if !self.sidebar.update(cx, SidebarPanel::dismiss_popover) {
                    cx.propagate();
                }
            }
            Some(ToolId::Atlas) => {
                let Some(home) = self.atlas_home() else {
                    cx.propagate();
                    return;
                };
                if !cancel_home_form(&home, window, cx) {
                    self.close_atlas_home(cx);
                }
            }
            None => cx.propagate(),
        }
    }
}

impl DesktopApp {
    pub(in crate::app) fn handle_import_build(
        &mut self,
        _: &ImportBuild,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.has_open_modal(cx) {
            self.open_import(window, cx);
        }
    }

    pub(in crate::app) fn handle_share_build(
        &mut self,
        _: &ShareBuild,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.has_open_modal(cx) {
            self.open_header_popover(HeaderPopover::Share, window, cx);
        }
    }

    pub(in crate::app) fn handle_connect_agent(
        &mut self,
        _: &ConnectAgent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.has_open_modal(cx) {
            self.open_header_popover(HeaderPopover::Agent, window, cx);
        }
    }

    /// Opens `popover` of the header: the agent popover on the page that shows, and the others over
    /// the open build.
    pub fn open_header_popover(
        &mut self,
        popover: HeaderPopover,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if popover != HeaderPopover::Agent {
            self.select_tool(ToolId::Builds, window, cx);
            self.close_builds_home(cx);
        }
        self.header
            .update(cx, |header, cx| header.open_popover(popover, window, cx));
    }

    /// Pins the stats of the open build, so that the stats list shows the changes from now.
    pub(in crate::app) fn handle_pin_stats(
        &mut self,
        _: &PinStats,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.has_open_modal(cx) || self.active_tool() != Some(ToolId::Builds) {
            return;
        }
        self.sidebar.update(cx, SidebarPanel::pin_stats);
    }
}

/// Cancels the inline form of `home`. Returns `false` when it has none.
fn cancel_home_form<H: DocumentHome>(
    home: &Entity<H>,
    window: &mut Window,
    cx: &mut Context<DesktopApp>,
) -> bool {
    let has_form = home.read(cx).pending_label().is_some();
    if has_form {
        home.update(cx, |home, cx| home.cancel_pending(window, cx));
    }
    has_form
}
