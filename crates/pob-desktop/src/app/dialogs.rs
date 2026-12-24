//! Builds home page and shell dialogs of [`DesktopApp`]: `Save As`, `Manage Loadouts`, the
//! `Loadouts` help, `Similar builds on poe.ninja`, Monster Library, and the quick switcher.

use gpui::{AnyElement, App, AppContext, Context, Entity, Focusable, Window};
use pob_build::MonsterLibrary;

use super::DesktopApp;
use crate::actions::ToggleQuickSwitcher;
use crate::dialogs::host::GuardSaveCallbacks;
use crate::dialogs::loadouts::ManageLoadoutsModal;
use crate::dialogs::monster_library::MonsterLibraryModal;
use crate::dialogs::quick_switcher::{
    BuildObjects, QuickSwitcher, SwitcherEvent, SwitcherRow, SwitcherTarget, build_rows, game_row,
    object_rows, window_rows,
};
use crate::dialogs::save_as::{SaveAsModal, SaveAsTarget};
use crate::dialogs::similar_builds::SimilarBuildsModal;
use crate::home::builds::{BuildsHome, BuildsHomeEvent};
use crate::home::document_home::DocumentHome;
use crate::rail::{Page, ToolId};
use crate::tabs::TabId;
use crate::widgets::document_list::ListBanner;
use crate::widgets::input::key_repeat;
use crate::windows;

impl DesktopApp {
    /// Whether the Builds home page is currently shown.
    #[must_use]
    pub const fn is_builds_home_open(&self) -> bool {
        self.builds_home.is_some()
    }

    /// Active Builds home page entity when shown.
    #[must_use]
    pub fn builds_home(&self) -> Option<Entity<BuildsHome>> {
        self.builds_home.as_ref().map(|(home, _)| home.clone())
    }

    /// Opens the Builds home page in place of the sidebar and active tab.
    pub fn open_builds_home(
        &mut self,
        initial_banner: Option<ListBanner>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.active_tool = ToolId::Builds;
        // An open home keeps its folder, search, form, and clipboard.
        if let Some((home, _)) = &self.builds_home {
            let focus = home.focus_handle(cx);
            home.update(cx, |home, cx| home.set_banner(initial_banner, cx));
            self.tab_focus = Some(focus.clone());
            window.focus(&focus, cx);
            self.sync_window_title(window, cx);
            cx.notify();
            return;
        }
        let home = cx.new(|cx| BuildsHome::new(self.session.clone(), initial_banner, window, cx));
        let focus = home.focus_handle(cx);
        let sub = cx.subscribe_in(&home, window, |this, _, event, window, cx| match event {
            // After an open of a build of the other game, the page of that game shows.
            BuildsHomeEvent::Back => this.show_build(window, cx),
            BuildsHomeEvent::NewBuild => {
                this.close_builds_home(cx);
                this.request_new_build(cx);
            }
            BuildsHomeEvent::Open(path) => this.request_load_saved(path.clone(), window, cx),
            BuildsHomeEvent::OpenXml(path) => this.request_import_file(path.clone(), cx),
            BuildsHomeEvent::Import(request) => this.request_import(request.clone(), cx),
            BuildsHomeEvent::Compared => this.select_tab(TabId::Compare, cx),
        });
        self.builds_home = Some((home, sub));
        self.tab_focus = Some(focus.clone());
        window.focus(&focus, cx);
        self.sync_window_title(window, cx);
        cx.notify();
    }

    /// Closes the Builds home page and returns to the open build workspace.
    pub fn close_builds_home(&mut self, cx: &mut Context<Self>) {
        if self.builds_home.take().is_some() {
            self.tab_focus = Some(self.focus_handle.clone());
            cx.notify();
        }
    }

    /// Whether the import panel asks before an import replaces the open build.
    pub(super) fn is_confirming_import(&self, cx: &App) -> bool {
        self.builds_home
            .as_ref()
            .is_some_and(|(home, _)| home.read(cx).import_panel().read(cx).is_confirming())
    }

    /// The question of the import panel, over the window.
    pub(super) fn import_dialog(&self, cx: &App) -> Option<AnyElement> {
        let (home, _) = self.builds_home.as_ref()?;
        let import = home.read(cx).import_panel();
        import.read(cx).dialog(&import.downgrade())
    }

    /// Whether the `Save As` modal is currently open.
    #[must_use]
    pub const fn is_save_as_open(&self) -> bool {
        self.dialogs.is_save_as_open()
    }

    /// Whether the `Manage Loadouts` modal is currently open.
    #[must_use]
    pub const fn is_manage_loadouts_open(&self) -> bool {
        self.dialogs.is_manage_loadouts_open()
    }

    /// Whether the `Loadouts` help modal is currently open.
    #[must_use]
    pub const fn is_loadouts_help_open(&self) -> bool {
        self.dialogs.is_loadouts_help_open()
    }

    /// Whether the Specter or Beast Library modal is currently open.
    #[must_use]
    pub const fn is_monster_library_open(&self) -> bool {
        self.dialogs.is_monster_library_open()
    }

    /// Active `Similar builds on poe.ninja` modal entity when open.
    #[must_use]
    pub fn similar_builds_modal(&self) -> Option<Entity<SimilarBuildsModal>> {
        self.dialogs.similar_builds_modal()
    }

    /// Active `Save As` modal entity when open.
    #[must_use]
    pub fn save_as_modal(&self) -> Option<Entity<SaveAsModal>> {
        self.dialogs.save_as_modal()
    }

    /// Active `Manage Loadouts` modal entity when open.
    #[must_use]
    pub fn manage_loadouts_modal(&self) -> Option<Entity<ManageLoadoutsModal>> {
        self.dialogs.manage_loadouts_modal()
    }

    /// Active Monster Library modal entity when open.
    #[must_use]
    pub fn monster_library_modal(&self) -> Option<Entity<MonsterLibraryModal>> {
        self.dialogs.monster_library_modal()
    }

    /// Opens the `Save As` dialog of the build.
    pub fn open_save_as_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let game = self.session.read(cx).active_game();
        self.dialogs.open_save_as(
            SaveAsTarget::Build(self.session.clone(), game),
            |this: &mut Self| &mut this.dialogs,
            window,
            cx,
        );
    }

    /// Opens `Manage Loadouts`.
    pub fn open_manage_loadouts(&mut self, cx: &mut Context<Self>) {
        self.dialogs.open_manage_loadouts(
            self.session.clone(),
            |this: &mut Self| &mut this.dialogs,
            cx,
        );
    }

    /// Opens the Specter or Beast Library modal.
    pub fn open_monster_library(
        &mut self,
        library: MonsterLibrary,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.dialogs.open_monster_library(
            self.session.clone(),
            library,
            |this: &mut Self| &mut this.dialogs,
            window,
            cx,
        );
    }

    /// Opens `Similar builds on poe.ninja` for the active build. Without a build it does nothing.
    pub fn open_similar_builds(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(build) = self.session.read(cx).build().cloned() else {
            return;
        };
        self.dialogs.open_similar_builds(
            &self.session,
            build,
            |this: &mut Self| &mut this.dialogs,
            window,
            cx,
        );
    }

    /// Opens the `Loadouts` help dialog.
    pub fn open_loadouts_help(&mut self, cx: &mut Context<Self>) {
        self.dialogs.open_loadouts_help(cx);
    }

    /// Closes any open Save As, Loadouts, or Monster Library shell dialog.
    pub fn close_shell_dialog(&mut self, cx: &mut Context<Self>) {
        self.dialogs.close();
        cx.notify();
    }

    pub(super) fn guard_save_callbacks() -> GuardSaveCallbacks<Self> {
        GuardSaveCallbacks {
            saved: Self::save_next_guard_document,
            canceled: Self::cancel_pending_guard,
        }
    }
}

/// The quick switcher (Mod+K). A row runs where the focus was before the switcher opened.
impl DesktopApp {
    /// Whether the quick switcher is open.
    #[must_use]
    pub fn is_quick_switcher_open(&self) -> bool {
        self.dialogs.quick_switcher().is_some()
    }

    /// The open quick switcher.
    #[must_use]
    pub fn quick_switcher(&self) -> Option<Entity<QuickSwitcher>> {
        self.dialogs.quick_switcher()
    }

    /// Opens the switcher, or closes the open one. It lists the commands at the focus, so it reads
    /// them before it takes the focus.
    pub(super) fn handle_toggle_quick_switcher(
        &mut self,
        _: &ToggleQuickSwitcher,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !key_repeat::is_repeat(cx) {
            self.toggle_quick_switcher(window, cx);
        }
    }

    pub(super) fn toggle_quick_switcher(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_quick_switcher_open() {
            self.close_quick_switcher(None, false, window, cx);
            return;
        }
        if self.has_open_modal(cx) {
            return;
        }
        let previous_focus = window.focused(cx);
        let places = self.quick_switcher_places(window, cx);
        let modal = cx.new(|cx| QuickSwitcher::new(places, window, cx));
        let sub = cx.subscribe_in(&modal, window, |this, _, event, window, cx| match event {
            SwitcherEvent::Run { target, new_window } => {
                this.close_quick_switcher(Some(target.clone()), *new_window, window, cx);
            }
            SwitcherEvent::Close => this.close_quick_switcher(None, false, window, cx),
        });
        let search = modal.read(cx).search_focus(cx);
        window.focus(&search, cx);
        self.dialogs.show_quick_switcher(modal, previous_focus, sub);
        cx.notify();
    }

    /// The rows of the switcher besides the commands of the actions: the game switch, the pages,
    /// the other windows, the saved builds, and the loadouts, socket groups, items, passives,
    /// stats, and options of the build.
    fn quick_switcher_places(&self, window: &Window, cx: &App) -> Vec<SwitcherRow> {
        let session = self.session.read(cx);
        let mut rows = Vec::new();
        if session.build().is_some() {
            rows.push(game_row(session.active_game()));
            rows.extend(Page::all().map(SwitcherRow::page));
        }
        rows.extend(window_rows(window.window_handle().window_id(), cx));
        // A read error shows on the Builds home page; here the switcher only has no build rows. The
        // read is quick for a local folder, as for the recent builds of the rail menu.
        let builds = session
            .build_session()
            .library()
            .list_saved_builds()
            .unwrap_or_default();
        rows.extend(build_rows(&builds));
        if let Some(build) = session.build() {
            let objects = BuildObjects {
                nodes: self.tree.read(cx).allocated_named_nodes(cx),
                stats: self.calcs.read(cx).stat_entries(cx),
                config: self.config.read(cx).option_entries(cx),
            };
            rows.extend(object_rows(build, objects));
        }
        rows
    }

    /// Closes the switcher, returns the focus, and runs `target` there. A saved build opens in a
    /// new window when `new_window` is set; other targets ignore it.
    fn close_quick_switcher(
        &mut self,
        target: Option<SwitcherTarget>,
        new_window: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.is_quick_switcher_open() {
            return;
        }
        let focus = self
            .dialogs
            .close_quick_switcher()
            .filter(|handle| handle.is_rendered(window))
            .unwrap_or_else(|| self.default_focus_handle(cx));
        window.focus(&focus, cx);
        cx.notify();
        match target {
            // The dispatch waits until this update ends, so the handlers of the shell can run.
            Some(SwitcherTarget::Action(action)) => window.dispatch_action(action, cx),
            Some(SwitcherTarget::Page(page)) => self.open_page(page, window, cx),
            Some(SwitcherTarget::Window(other)) => cx.defer(move |cx| {
                let _ = other.update(cx, |_, window, _| window.activate_window());
            }),
            Some(SwitcherTarget::Build(path)) if new_window => {
                cx.defer(move |cx| windows::open_saved_build(path, cx));
            }
            Some(SwitcherTarget::Build(path)) => self.open_recent_build(path, window, cx),
            Some(SwitcherTarget::Loadout(selection)) => {
                self.session
                    .update(cx, |session, cx| session.switch_loadout(selection, cx));
            }
            Some(SwitcherTarget::SkillGroup(index)) => {
                self.select_tab(TabId::Skills, cx);
                self.skills
                    .update(cx, |skills, cx| skills.select_group(index, cx));
            }
            Some(SwitcherTarget::Item(id)) => {
                self.select_tab(TabId::Items, cx);
                self.items
                    .update(cx, |items, cx| items.open_build_item(id, cx));
            }
            Some(SwitcherTarget::Node(id)) => {
                self.select_tab(TabId::Tree, cx);
                self.tree.update(cx, |tree, cx| tree.center_on_node(id, cx));
            }
            Some(SwitcherTarget::Stat(stat)) => {
                self.select_tab(TabId::Calcs, cx);
                self.calcs.update(cx, |calcs, cx| calcs.show_stat(stat, cx));
            }
            Some(SwitcherTarget::Game(game)) => self.request_switch_game(game, cx),
            Some(SwitcherTarget::ConfigOption { id, label }) => {
                self.select_tab(TabId::Configuration, cx);
                self.config
                    .update(cx, |config, cx| config.show_option(&id, &label, cx));
            }
            None => {}
        }
    }
}
