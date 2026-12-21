//! The workspace tabs of [`DesktopApp`]: selection, the startup tab, and imports.

use gpui::{AnyElement, Context, Entity, Focusable, prelude::*};

use super::{DesktopApp, PendingGuard, status};
use crate::rail::ToolId;
use crate::tabs::TabId;
use crate::tabs::agent::AgentTab;
use crate::tabs::calcs::CalcsTab;
use crate::tabs::compare::CompareTab;
use crate::tabs::config::ConfigTab;
use crate::tabs::import::opened_link::OpenedLinkImport;
use crate::tabs::import::{ImportRequest, ImportTab};
use crate::tabs::items::ItemsTab;
use crate::tabs::notes::NotesTab;
use crate::tabs::party::PartyTab;
use crate::tabs::skills::SkillsTab;

impl DesktopApp {
    /// The Import/Export Build tab.
    #[must_use]
    pub const fn import_tab(&self) -> &Entity<ImportTab> {
        &self.import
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

    /// The Agent tab.
    #[must_use]
    pub const fn agent_tab(&self) -> &Entity<AgentTab> {
        &self.agent
    }

    /// The Configuration tab.
    #[must_use]
    pub const fn config_tab(&self) -> &Entity<ConfigTab> {
        &self.config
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

    /// Imports a build. An import to a new build asks about unsaved changes first; upstream asks
    /// its own question before an import to the active build.
    pub fn request_import(&mut self, request: ImportRequest, cx: &mut Context<Self>) {
        self.commit_party_draft(cx);
        if request.target == pob_build::ImportTarget::New
            && self.session.read(cx).has_unsaved_work()
        {
            self.pending_guard = Some(PendingGuard::Import(request));
            cx.notify();
            return;
        }
        self.session.update(cx, |session, cx| {
            session.import_build(request.code, request.target, request.import_link, cx);
        });
    }

    /// Opens a build downloaded from a protocol link. Reuses this window only when it still shows
    /// the empty, unmodified startup build; otherwise opens the build in a new window (or native
    /// tab on macOS) so the current build and its unsaved work stay untouched with no prompt.
    pub(super) fn open_protocol_link(&mut self, request: ImportRequest, cx: &mut Context<Self>) {
        if self.is_empty_startup_window(cx) {
            self.session.update(cx, |session, cx| {
                session.import_build(request.code, request.target, request.import_link, cx);
            });
            return;
        }
        cx.defer(move |cx| crate::windows::open_imported_build(request, cx));
    }

    /// Whether this window still shows only the empty, unmodified startup build (nothing loaded
    /// or edited, no home page, no saved or edited atlas tree, and no open modal).
    fn is_empty_startup_window(&mut self, cx: &mut Context<Self>) -> bool {
        self.commit_party_draft(cx);
        self.active_tool == ToolId::Builds
            && !self.is_builds_home_open()
            && self.atlas.controller.read(cx).is_untouched()
            && !self.has_open_modal(cx)
            && self.session.read(cx).is_empty_startup_build()
    }

    pub(super) fn sync_startup_tab(&mut self, cx: &mut Context<Self>) {
        if !self.startup_tab_pending || self.active_tab.is_some() {
            return;
        }
        let session = self.session.read(cx);
        if session.is_loading_startup() {
            return;
        }
        let Some(status) = session.status() else {
            return;
        };
        let loaded = status
            .session_status
            .loaded_games
            .contains(&status.session_status.active_game);
        self.startup_tab_pending = false;
        self.apply_tab(TabId::startup_tab(loaded), false, cx);
    }

    /// Shows `tab` and closes the Builds home page if it is open. The previous tab resets its
    /// transient state, and the new tab gets the focus.
    pub fn select_tab(&mut self, tab: TabId, cx: &mut Context<Self>) {
        self.apply_tab(tab, true, cx);
    }

    fn apply_tab(&mut self, tab: TabId, close_home: bool, cx: &mut Context<Self>) {
        if close_home {
            self.active_tool = ToolId::Builds;
            self.builds_home = None;
        }
        if self.active_tab == Some(TabId::ImportExport) && tab != TabId::ImportExport {
            self.import.update(cx, ImportTab::leave);
        }
        if self.active_tab == Some(TabId::Configuration) && tab != TabId::Configuration {
            self.config.update(cx, ConfigTab::leave);
        }
        if self.active_tab == Some(TabId::Items) && tab != TabId::Items {
            self.items.update(cx, ItemsTab::leave);
        }
        if self.active_tab == Some(TabId::Party) && tab != TabId::Party {
            self.party_tab().update(cx, PartyTab::leave);
        }
        if self.active_tab != Some(tab) {
            let shown = tab == TabId::Compare;
            self.compare
                .update(cx, |compare, cx| compare.set_shown(shown, cx));
        }
        // The focus leaves the previous tab, which is no longer drawn, so that the shell
        // shortcuts keep working. Upstream puts the caret in the notes when the Notes tab opens.
        // When the Builds home page stays open (e.g. startup load failure), keep its focus.
        if self.active_tab != Some(tab) && !self.is_builds_home_open() {
            self.tab_focus = Some(match tab {
                TabId::Notes => self.notes.read(cx).area().read(cx).focus_handle(cx),
                TabId::ImportExport
                | TabId::Agent
                | TabId::Tree
                | TabId::Skills
                | TabId::Items
                | TabId::Calcs
                | TabId::Configuration
                | TabId::Party
                | TabId::Compare => self.focus_handle.clone(),
            });
        }
        self.active_tab = Some(tab);
        self.sidebar
            .update(cx, |sidebar, cx| sidebar.set_active_tab(Some(tab), cx));
        cx.notify();
    }

    pub(super) fn render_active_tab(&self, cx: &Context<Self>) -> AnyElement {
        match self.active_tab {
            Some(TabId::Tree) => self.tree.clone().into_any_element(),
            Some(TabId::Skills) => self.skills.clone().into_any_element(),
            Some(TabId::ImportExport) => self.import.clone().into_any_element(),
            Some(TabId::Notes) => self.notes.clone().into_any_element(),
            Some(TabId::Agent) => self.agent.clone().into_any_element(),
            Some(TabId::Items) => self.items.clone().into_any_element(),
            Some(TabId::Calcs) => self.calcs.clone().into_any_element(),
            Some(TabId::Configuration) => self.config.clone().into_any_element(),
            Some(TabId::Party) => self.party.clone().into_any_element(),
            Some(TabId::Compare) => self.compare.clone().into_any_element(),
            None => status::render_status_area(&self.session, cx).into_any_element(),
        }
    }
}
