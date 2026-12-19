//! Keyboard action handlers of [`DesktopApp`]: undo, redo, save, quit, tab selection, import,
//! close build, and popover dismissal. Every handler except quit waits while a dialog is open.

use gpui::{Context, Focusable, Window};

use super::DesktopApp;
use crate::actions::FocusSearch;
use crate::actions::{CloseBuild, DismissPopover, OpenImport, Quit, Redo, Save, Undo};
use crate::session::SessionController;
use crate::tabs::TabId;
use crate::tabs::config::FocusConfigSearch;

impl DesktopApp {
    pub(super) fn handle_undo(&mut self, _: &Undo, _: &mut Window, cx: &mut Context<Self>) {
        if !self.has_open_modal(cx) {
            self.session.update(cx, SessionController::undo);
        }
    }

    pub(super) fn handle_redo(&mut self, _: &Redo, _: &mut Window, cx: &mut Context<Self>) {
        if !self.has_open_modal(cx) {
            self.session.update(cx, SessionController::redo);
        }
    }

    pub(super) fn handle_save(&mut self, _: &Save, window: &mut Window, cx: &mut Context<Self>) {
        if !self.has_open_modal(cx) {
            self.quick_save(window, cx);
        }
    }

    /// Saves a named build. An unnamed build opens `Saved builds` to name it.
    pub(super) fn quick_save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
            self.open_builds_dialog(None, window, cx);
        }
    }

    pub(super) fn handle_quit(&mut self, _: &Quit, _: &mut Window, cx: &mut Context<Self>) {
        self.request_quit(cx);
    }

    /// Ctrl+F of the Configuration tab and of the Config view of the Compare tab.
    pub(super) fn handle_focus_config_search(
        &mut self,
        _: &FocusConfigSearch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.has_open_modal(cx) {
            return;
        }
        let search = self
            .compare
            .read(cx)
            .config_search(cx)
            .filter(|_| self.active_tab == Some(TabId::Compare))
            .unwrap_or_else(|| self.config.read(cx).search().focus_handle(cx));
        window.focus(&search, cx);
    }

    pub(super) fn handle_select_tab_number(&mut self, number: u8, cx: &mut Context<Self>) {
        if !self.has_open_modal(cx)
            && let Some(tab) = TabId::from_shortcut_number(number)
        {
            self.select_tab(tab, cx);
        }
    }

    pub(super) fn handle_open_import(
        &mut self,
        _: &OpenImport,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.has_open_modal(cx) {
            self.select_tab(TabId::import_tab(), cx);
            self.tab_focus = Some(self.import.read(cx).import_focus_handle(cx));
        }
    }

    pub(super) fn handle_close_build(
        &mut self,
        _: &CloseBuild,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.has_open_modal(cx) {
            self.request_close_build(window, cx);
        }
    }

    pub(super) fn handle_focus_calcs_search(
        &mut self,
        _: &FocusSearch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.has_open_modal(cx) && self.active_tab == Some(TabId::Calcs) {
            self.calcs
                .update(cx, |calcs, cx| calcs.focus_search(window, cx));
        }
    }

    pub(super) fn handle_dismiss_popover(
        &mut self,
        _: &DismissPopover,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.has_open_modal(cx) {
            self.sidebar.update(cx, |sidebar, cx| {
                sidebar.dismiss_popover(cx);
            });
        }
    }
}
