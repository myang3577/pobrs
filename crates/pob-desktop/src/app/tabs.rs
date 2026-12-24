//! The workspace tabs of [`DesktopApp`]: selection and the page that a window opens with.

use gpui::{AnyElement, Context, Entity, Focusable, Window, prelude::*};

use super::{DesktopApp, status};
use crate::home::builds::import::opened_link::OpenedLinkImport;
use crate::rail::{Page, ToolId};
use crate::session::ImportRequest;
use crate::tabs::{
    TabId, calcs::CalcsTab, compare::CompareTab, config::ConfigTab, craft::CraftTab,
    items::ItemsTab, notes::NotesTab, overview::OverviewTab, party::PartyTab, skills::SkillsTab,
};

impl DesktopApp {
    /// The Overview tab.
    #[must_use]
    pub const fn overview_tab(&self) -> &Entity<OverviewTab> {
        &self.overview
    }

    /// The Items tab.
    #[must_use]
    pub const fn items_tab(&self) -> &Entity<ItemsTab> {
        &self.items
    }

    /// The Calcs tab.
    #[must_use]
    pub const fn calcs(&self) -> &Entity<CalcsTab> {
        &self.calcs
    }

    /// The Notes tab.
    #[must_use]
    pub const fn notes_tab(&self) -> &Entity<NotesTab> {
        &self.notes
    }

    /// The Config tab.
    #[must_use]
    pub const fn config_tab(&self) -> &Entity<ConfigTab> {
        &self.config
    }

    /// The Crafting tool.
    #[must_use]
    pub const fn craft_tab(&self) -> &Entity<CraftTab> {
        &self.craft
    }

    /// The Skills tab.
    #[must_use]
    pub const fn skills_tab(&self) -> &Entity<SkillsTab> {
        &self.skills
    }

    /// The Party tab.
    pub(crate) const fn party_tab(&self) -> &Entity<PartyTab> {
        &self.party
    }

    /// The Compare tab.
    #[must_use]
    pub const fn compare_tab(&self) -> &Entity<CompareTab> {
        &self.compare
    }

    /// The import of links that the operating system sent to the app.
    #[must_use]
    pub const fn opened_link(&self) -> &Entity<OpenedLinkImport> {
        &self.opened_link
    }

    /// Opens a build downloaded from a protocol link. Reuses this window when it has only an
    /// empty, unmodified build; otherwise opens the build in a new window (or native tab on macOS)
    /// so the open builds and their unsaved work stay untouched with no prompt.
    pub(super) fn open_protocol_link(&mut self, request: ImportRequest, cx: &mut Context<Self>) {
        if self.is_empty_window(cx) {
            self.close_builds_home(cx);
            self.session.update(cx, |session, cx| {
                session.import_build(request.code, request.target, request.import_link, cx);
            });
            return;
        }
        cx.defer(move |cx| crate::windows::open_imported_build(request, cx));
    }

    /// Whether this window has only empty, unmodified builds (no saved or edited atlas tree of
    /// either game, and no open modal). The Builds home page can be open, as after Close Build.
    fn is_empty_window(&mut self, cx: &mut Context<Self>) -> bool {
        self.commit_party_draft(cx);
        self.active_tool == ToolId::Builds
            && self.atlas.controller.read(cx).is_untouched()
            && !self.has_open_modal(cx)
            && self.session.read(cx).is_empty_build()
            && self
                .session
                .read(cx)
                .kept_build()
                .is_none_or(|kept| kept.is_empty)
    }

    /// Opens the first page of a game that has none yet: the overview of the last build, the tree
    /// of an empty build, or the Builds page with the error when the data of the game did not
    /// load.
    pub(super) fn sync_startup_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        if self.active_tab.is_some() || session.is_loading_startup() || session.status().is_none() {
            return;
        }
        let is_loaded = session.is_data_loaded(session.active_game());
        let is_saved = session
            .build()
            .is_some_and(|build| build.session.active_build_name.is_some());
        let tab = if is_saved {
            TabId::Overview
        } else {
            TabId::Tree
        };
        self.open_tab(tab, false, cx);
        if !is_loaded {
            self.open_builds_home(None, window, cx);
        }
    }

    /// Shows `tab` and closes the Builds home page if it is open. The previous tab resets its
    /// transient state, and the new tab gets the focus.
    pub fn select_tab(&mut self, tab: TabId, cx: &mut Context<Self>) {
        let was_shown = self.active_page() == Some(Page::Tab(tab));
        self.active_tool = ToolId::Builds;
        self.builds_home = None;
        self.open_tab(tab, was_shown, cx);
    }

    /// Selects `tab` and keeps an open Builds home page.
    pub(super) fn set_build_tab(&mut self, tab: TabId, cx: &mut Context<Self>) {
        let was_shown = self.active_page() == Some(Page::Tab(tab));
        self.open_tab(tab, was_shown, cx);
    }

    fn open_tab(&mut self, tab: TabId, was_shown: bool, cx: &mut Context<Self>) {
        // The focus leaves the previous page, which is no longer drawn, so that the shell
        // shortcuts keep working. Upstream puts the caret in the notes when the Notes tab opens.
        // When the Builds home page stays open (e.g. startup load failure), keep its focus.
        if !was_shown && !self.is_builds_home_open() {
            self.tab_focus = Some(match tab {
                TabId::Notes => self.notes.read(cx).area().read(cx).focus_handle(cx),
                TabId::Overview
                | TabId::Tree
                | TabId::Skills
                | TabId::Items
                | TabId::Calcs
                | TabId::Configuration
                | TabId::Party
                | TabId::Compare => self.focus_handle.clone(),
            });
        }
        self.show_tab(Some(tab), cx);
    }

    /// Makes `tab` the active tab. The previous tab resets its transient state.
    pub(super) fn show_tab(&mut self, tab: Option<TabId>, cx: &mut Context<Self>) {
        self.active_tab = tab;
        self.sync_open_page(cx);
        cx.notify();
    }

    /// Makes `tool` the active tool. The page of the previous tool resets its transient state.
    pub(super) fn set_tool(&mut self, tool: ToolId, cx: &mut Context<Self>) {
        self.active_tool = tool;
        self.sync_open_page(cx);
    }

    /// Tells the pages when they open and when another page or tool takes their place. A Builds
    /// home page over a tab does not close the tab.
    fn sync_open_page(&mut self, cx: &mut Context<Self>) {
        let open = match self.active_tool {
            ToolId::Builds => self.active_tab.map(Page::Tab),
            ToolId::Atlas => Some(Page::Atlas),
            ToolId::Crafting => Some(Page::Crafting),
        };
        let left = std::mem::replace(&mut self.open_page, open);
        if left == open {
            return;
        }
        match left {
            Some(Page::Tab(TabId::Configuration)) => self.config.update(cx, ConfigTab::leave),
            Some(Page::Tab(TabId::Items)) => self.items.update(cx, ItemsTab::leave),
            Some(Page::Tab(TabId::Party)) => self.party_tab().update(cx, PartyTab::leave),
            Some(Page::Tab(TabId::Compare)) => self.set_compare_shown(false, cx),
            Some(Page::Crafting) => self.craft.update(cx, CraftTab::leave),
            _ => {}
        }
        match open {
            Some(Page::Tab(TabId::Compare)) => self.set_compare_shown(true, cx),
            Some(Page::Crafting) => self.craft.update(cx, CraftTab::open),
            _ => {}
        }
    }

    fn set_compare_shown(&self, shown: bool, cx: &mut Context<Self>) {
        self.compare
            .update(cx, |compare, cx| compare.set_shown(shown, cx));
    }

    pub(super) fn render_active_tab(&self, cx: &Context<Self>) -> AnyElement {
        match self.active_tab {
            Some(TabId::Overview) => self.overview.clone().into_any_element(),
            Some(TabId::Tree) => self.tree.clone().into_any_element(),
            Some(TabId::Skills) => self.skills.clone().into_any_element(),
            Some(TabId::Notes) => self.notes.clone().into_any_element(),
            Some(TabId::Items) => self.items.clone().into_any_element(),
            Some(TabId::Calcs) => self.calcs.clone().into_any_element(),
            Some(TabId::Configuration) => self.config.clone().into_any_element(),
            Some(TabId::Party) => self.party.clone().into_any_element(),
            Some(TabId::Compare) => self.compare.clone().into_any_element(),
            None => status::render_loading(&self.session, cx).into_any_element(),
        }
    }
}
