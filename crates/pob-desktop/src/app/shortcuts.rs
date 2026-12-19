//! Keyboard action handlers of [`DesktopApp`]: undo, redo, save, tab selection, import, close
//! build, and popover dismissal. Every handler waits while a dialog is open, and save, tab
//! selection, import, and close build ignore the repeats of a held key.

use gpui::{Context, Focusable, Window};
use rubigo::controls::text_edit;

use super::DesktopApp;
use crate::actions::{CloseBuild, DismissPopover, OpenImport, Redo, Save, Undo};
use crate::actions::{FocusSearch, in_text_control};
use crate::key_repeat;
use crate::session::SessionController;
use crate::tabs::TabId;
use crate::tabs::config::FocusConfigSearch;

impl DesktopApp {
    /// Undoes the last build edit. The Undo menu item also comes here from a text control, whose
    /// own undo it runs instead.
    pub(super) fn handle_undo(&mut self, _: &Undo, window: &mut Window, cx: &mut Context<Self>) {
        if in_text_control(window) {
            window.dispatch_action(Box::new(text_edit::Undo), cx);
        } else if !self.has_open_modal(cx) {
            self.session.update(cx, SessionController::undo);
        }
    }

    /// Redoes the last undone build edit, or the text edit as [`Self::handle_undo`] does.
    pub(super) fn handle_redo(&mut self, _: &Redo, window: &mut Window, cx: &mut Context<Self>) {
        if in_text_control(window) {
            window.dispatch_action(Box::new(text_edit::Redo), cx);
        } else if !self.has_open_modal(cx) {
            self.session.update(cx, SessionController::redo);
        }
    }

    pub(super) fn handle_save(&mut self, _: &Save, window: &mut Window, cx: &mut Context<Self>) {
        if !self.has_open_modal(cx) && !key_repeat::is_repeat(cx) {
            self.quick_save(window, cx);
        }
    }

    /// Saves a named build. An unnamed build opens `Saved builds` to name it. A save that runs
    /// takes no second one.
    pub(super) fn quick_save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
            self.open_builds_dialog(None, window, cx);
        }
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
            && !key_repeat::is_repeat(cx)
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
        if !self.has_open_modal(cx) && !key_repeat::is_repeat(cx) {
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
        if !self.has_open_modal(cx) && !key_repeat::is_repeat(cx) {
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
