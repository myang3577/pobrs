//! The shortcuts that mean the same in every view: Mod+F searches the active view, Mod+C copies
//! the hovered object, else the selected one (in the error dialog, the crash log), and Mod+V
//! pastes where the clipboard fits. A build code or link that is pasted outside a text field
//! opens the Builds page with it.

use gpui::{Context, Entity, Focusable, Window};
use pob_build::{BuildInputKind, check_build_input};
use pob_core::tree_url::{find_atlas_code, find_atlas_link};

use super::super::DesktopApp;
use crate::actions::{CopyObject, FocusSearch, PasteObject};
use crate::home::atlas::AtlasHome;
use crate::home::builds::BuildsHome;
use crate::home::document_home::DocumentHome;
use crate::rail::{ToolId, View};
use crate::tabs::TabId;
use crate::tabs::items::ItemsTab;
use crate::tabs::skills::SkillsTab;
use crate::tabs::tree::TreeTab;

impl DesktopApp {
    pub(in crate::app) fn handle_focus_search(
        &mut self,
        _: &FocusSearch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.has_open_modal(cx) {
            return;
        }
        if self.view == View::Database {
            if let Some(page) = &self.database_page {
                window.focus(&page.focus_handle(cx), cx);
            }
            return;
        }
        if self.active_tool().is_none() {
            return;
        }
        if self.active_tool() == Some(ToolId::Atlas) {
            let search = if let Some(home) = self.atlas_home() {
                home.read(cx).search_focus_handle(cx)
            } else {
                self.atlas_workspace()
                    .read(cx)
                    .search_input()
                    .focus_handle(cx)
            };
            window.focus(&search, cx);
            return;
        }
        if let Some((home, _)) = &self.builds_home {
            let search = home.read(cx).search_focus_handle(cx);
            window.focus(&search, cx);
            return;
        }
        let Some(tab) = self.active_tab else {
            return;
        };
        let search = match tab {
            TabId::Items => {
                self.items
                    .update(cx, |items, cx| items.find_upgrades(window, cx));
                return;
            }
            TabId::Tree => Some(self.tree.read(cx).search_input.focus_handle(cx)),
            TabId::Calcs => Some(self.calcs.read(cx).search().focus_handle(cx)),
            TabId::Configuration => Some(self.config.read(cx).search().focus_handle(cx)),
            TabId::Compare => self.compare.read(cx).config_search(cx),
            _ => None,
        };
        if let Some(search) = search {
            window.focus(&search, cx);
        }
    }

    pub(in crate::app) fn handle_copy_object(
        &mut self,
        _: &CopyObject,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.copy_crash(cx) || self.has_open_modal(cx) || self.active_tool().is_none() {
            return;
        }
        if self.active_tool() == Some(ToolId::Atlas) {
            if let Some(home) = self.atlas_home() {
                home.update(cx, AtlasHome::copy_selected);
            } else {
                self.atlas.workspace.update(cx, |workspace, cx| {
                    workspace.copy_active_link_if_unhovered(cx);
                });
            }
            return;
        }
        if let Some(home) = self.builds_home() {
            home.update(cx, BuildsHome::copy_selected);
            return;
        }
        match self.active_tab {
            Some(TabId::Tree) => self.tree.update(cx, TreeTab::copy_hovered_node),
            Some(TabId::Items) => self.items.update(cx, ItemsTab::copy_item),
            Some(TabId::Skills) => self.skills.update(cx, SkillsTab::copy_group),
            _ => {}
        }
    }

    pub(in crate::app) fn handle_paste_object(
        &mut self,
        _: &PasteObject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.has_open_modal(cx) {
            return;
        }
        let pasted = match self.active_tool() {
            Some(ToolId::Builds) => paste_into_home(self.builds_home(), window, cx),
            Some(ToolId::Atlas) => paste_into_home(self.atlas_home(), window, cx),
            None => false,
        };
        if pasted {
            return;
        }
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return;
        };
        if let Some(code) = find_atlas_code(&text) {
            self.request_import_atlas(code.to_owned(), window, cx);
            return;
        }
        if let Some(link) = find_atlas_link(&text) {
            self.request_import_atlas(link.to_owned(), window, cx);
            return;
        }
        let game = self.session.read(cx).active_game();
        if check_build_input(&text, game) != BuildInputKind::Invalid {
            self.open_import_with(&text, window, cx);
            return;
        }
        if self.active_tool() != Some(ToolId::Builds) || self.is_builds_home_open() {
            return;
        }
        match self.active_tab {
            Some(TabId::Items) => self
                .items
                .update(cx, |items, cx| items.paste_item(&text, cx)),
            Some(TabId::Skills) => self
                .skills
                .update(cx, |skills, cx| skills.paste_group(&text, cx)),
            _ => {}
        }
    }

    /// Opens the Builds page with `code` in its import field and the focus on the field.
    fn open_import_with(&mut self, code: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.open_import(window, cx);
        if let Some((home, _)) = &self.builds_home {
            let code_box = home.read(cx).import_panel().read(cx).code_box().clone();
            code_box.update(cx, |code_box, cx| code_box.set_text(code, cx));
        }
    }

    /// Opens the Builds page with the focus on its import field.
    pub(in crate::app) fn open_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_builds_home(None, window, cx);
        if let Some((home, _)) = &self.builds_home {
            let field = home.read(cx).import_panel().read(cx).field_focus(cx);
            window.focus(&field, cx);
            self.tab_focus = Some(field);
        }
    }
}

/// Pastes the list clipboard of `home` when it holds an entry. Returns whether it pasted.
fn paste_into_home<H: DocumentHome>(
    home: Option<Entity<H>>,
    window: &mut Window,
    cx: &mut Context<DesktopApp>,
) -> bool {
    let Some(home) = home.filter(|home| home.read(cx).has_clipboard()) else {
        return false;
    };
    home.update(cx, |home, cx| home.paste_clipboard(window, cx));
    true
}
