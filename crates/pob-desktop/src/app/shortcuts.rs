//! Keyboard action handlers of [`DesktopApp`]: undo, redo, save, quit, tab selection, import,
//! close build, and popover dismissal. Every handler except quit waits while a dialog is open.

use gpui::{Context, Window};

use super::DesktopApp;
use crate::actions::{CloseBuild, DismissPopover, OpenImport, Quit, Redo, Save, Undo};
use crate::tabs::TabId;
use crate::workbench::WorkbenchStore;

impl DesktopApp {
    pub(super) fn handle_undo(&mut self, _: &Undo, _: &mut Window, cx: &mut Context<Self>) {
        if !self.has_open_modal(cx) {
            self.store.update(cx, WorkbenchStore::undo);
        }
    }

    pub(super) fn handle_redo(&mut self, _: &Redo, _: &mut Window, cx: &mut Context<Self>) {
        if !self.has_open_modal(cx) {
            self.store.update(cx, WorkbenchStore::redo);
        }
    }

    pub(super) fn handle_save(&mut self, _: &Save, _: &mut Window, cx: &mut Context<Self>) {
        if self.has_open_modal(cx) {
            return;
        }
        let can_save = self
            .store
            .read(cx)
            .build()
            .is_some_and(|b| b.session.active_build_name.is_some() && b.session.is_dirty);
        if can_save {
            self.store.update(cx, |store, cx| {
                store.save_active_build(None::<fn(bool, &mut Context<WorkbenchStore>)>, cx);
            });
        }
    }

    pub(super) fn handle_quit(&mut self, _: &Quit, _: &mut Window, cx: &mut Context<Self>) {
        self.request_quit(cx);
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
        if !self.has_open_modal(cx)
            && let Some(tab) = TabId::import_tab()
        {
            self.select_tab(tab, cx);
            self.tab_focus = Some(self.import.read(cx).import_focus_handle(cx));
        }
    }

    pub(super) fn handle_close_build(
        &mut self,
        _: &CloseBuild,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.has_open_modal(cx) {
            self.request_close_build(cx);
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
