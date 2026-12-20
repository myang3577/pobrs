//! Keyboard action handlers of [`DesktopApp`]: undo, redo, save, save as, the build list, close
//! build, and popover dismissal. Every handler waits while a dialog is open, and save, save as,
//! the build list, and close build ignore the repeats of a held key.

use gpui::{Context, Window};
use rubigo::controls::text_edit;

use super::super::DesktopApp;
use crate::actions::{
    CloseBuild, DismissPopover, OpenBuildList, Redo, Save, SaveAs, Undo, in_text_control,
};
use crate::rail::ToolId;
use crate::session::SessionController;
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
            match self.active_tool {
                ToolId::Builds => self.session.update(cx, SessionController::undo),
                ToolId::Atlas => {}
            }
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
            match self.active_tool {
                ToolId::Builds => self.session.update(cx, SessionController::redo),
                ToolId::Atlas => {}
            }
        }
    }

    pub(in crate::app) fn handle_save(
        &mut self,
        _: &Save,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.has_open_modal(cx) && !key_repeat::is_repeat(cx) {
            match self.active_tool {
                ToolId::Builds => self.quick_save(window, cx),
                ToolId::Atlas => {}
            }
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
        if self.has_open_modal(cx) || key_repeat::is_repeat(cx) {
            return;
        }
        match self.active_tool {
            ToolId::Builds => {
                if self.session.read(cx).build().is_some() {
                    self.open_save_as_dialog(window, cx);
                }
            }
            ToolId::Atlas => {}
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

    pub(in crate::app) fn handle_close_build(
        &mut self,
        _: &CloseBuild,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.has_open_modal(cx)
            && !key_repeat::is_repeat(cx)
            && self.active_tool == ToolId::Builds
        {
            self.request_close_build(window, cx);
        }
    }

    pub(in crate::app) fn handle_dismiss_popover(
        &mut self,
        _: &DismissPopover,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.has_open_modal(cx) {
            return;
        }
        match self.active_tool {
            ToolId::Builds => {
                if let Some(home) = self.builds_home() {
                    if home.read(cx).pending_label().is_some() {
                        home.update(cx, |home, cx| home.cancel_pending(window, cx));
                    } else {
                        self.close_builds_home(cx);
                    }
                    return;
                }
                self.sidebar.update(cx, |sidebar, cx| {
                    sidebar.dismiss_popover(cx);
                });
            }
            ToolId::Atlas => {
                self.atlas.close_home();
                cx.notify();
            }
        }
    }
}
