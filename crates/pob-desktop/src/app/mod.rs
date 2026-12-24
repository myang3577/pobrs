//! Root desktop shell view: rails, header, sidebar, active workspace area, shortcuts, and close
//! guard.

mod agent;
mod crash;
mod dialogs;
mod events;
mod guard;
mod modals;
pub mod rail;
mod routing;
#[cfg(test)]
mod save_tests;
mod status;
mod tabs;
mod title;
mod tools;

use std::collections::VecDeque;

use gpui::{
    App, Context, Div, Entity, FocusHandle, Focusable, IntoElement, MouseButton, Render, Stateful,
    Subscription, Task, Window, div, prelude::*, px,
};
use pob_core::Game;
use pob_session::settings::CloseGuard;

use guard::PendingGuard;
use rail::UpdateButton;
use rubigo::{FocusNext, FocusPrevious, Theme, ToastId, ToastStack, Toasts};
use tools::game_page::GamePage;

use crate::atlas::AtlasTool;
use crate::dialogs::host::DialogHost;
use crate::dialogs::unsaved_changes::DirtyDocument;
use crate::header::{HeaderView, PendingClassChange};
use crate::home::builds::BuildsHome;
use crate::home::builds::import::opened_link::{OpenedLinkEvent, OpenedLinkImport};
use crate::rail::{Page, ToolId};
use crate::session::SessionController;
use crate::sidebar::SidebarPanel;
use crate::tabs::TabId;
use crate::tabs::calcs::{CalcsOverlays, CalcsTab, JumpToNode, OpenMonsterLibrary};
use crate::tabs::compare::CompareTab;
use crate::tabs::config::ConfigTab;
use crate::tabs::craft::CraftTab;
use crate::tabs::items::{ItemsTab, OpenInCraft};
use crate::tabs::notes::NotesTab;
use crate::tabs::overview::OverviewTab;
use crate::tabs::party::PartyTab;
use crate::tabs::skills::SkillsTab;
use crate::tabs::tree::TreeTab;
use crate::widgets::keywords::{self, KeywordOverlay};
use crate::windows::crash::{CrashReport, PendingCrashes};
use crate::windows::window_tabs::WindowTabBar;

/// The width of the toasts at the bottom left, as upstream `ToastNotification`.
const TOAST_WIDTH_PX: f32 = 312.;

/// Root view of the `pobrs` GPUI desktop application.
pub struct DesktopApp {
    session: Entity<SessionController>,
    window_tabs: Entity<WindowTabBar>,
    header: Entity<HeaderView>,
    sidebar: Entity<SidebarPanel>,
    overview: Entity<OverviewTab>,
    tree: Entity<TreeTab>,
    skills: Entity<SkillsTab>,
    items: Entity<ItemsTab>,
    craft: Entity<CraftTab>,
    notes: Entity<NotesTab>,
    config: Entity<ConfigTab>,
    calcs: Entity<CalcsTab>,
    party: Entity<PartyTab>,
    compare: Entity<CompareTab>,
    opened_link: Entity<OpenedLinkImport>,
    active_tool: ToolId,
    builds_home: Option<(Entity<BuildsHome>, Subscription)>,
    atlas: AtlasTool,
    /// The game whose page the window shows. It follows the active game of `session`.
    page_game: Game,
    /// The page of the other game.
    other_page: GamePage,
    active_tab: Option<TabId>,
    /// The page that was last told that it is open.
    open_page: Option<Page>,
    /// The focus target of a newly selected tab, applied after the next frame draws the tab.
    tab_focus: Option<FocusHandle>,
    alloc_mode: u32,
    about_open: bool,
    /// Whether the page rail shows as a side panel.
    page_rail_expanded: bool,
    /// The update button of the game rail.
    update_button: Option<UpdateButton>,
    pending_class_change: Option<PendingClassChange>,
    pending_guard: Option<PendingGuard>,
    guard_save_queue: VecDeque<DirtyDocument>,
    /// The report that the error dialog shows.
    crash: Option<CrashReport>,
    dialogs: DialogHost,
    close_guard: CloseGuard,
    /// The title of the window, which names the build and the session.
    window_title: String,
    /// Active agent change toast and its auto-dismiss timer for this window.
    agent_toast: Option<(ToastId, Task<()>)>,
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl DesktopApp {
    /// Creates the desktop shell bound to `session` and registers the window close guard.
    pub fn new(
        session: Entity<SessionController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let window_tabs = cx.new(|cx| WindowTabBar::new(window, cx));
        let header = cx.new(|cx| HeaderView::new(session.clone(), window, cx));
        let sidebar = cx.new(|cx| SidebarPanel::new(session.clone(), window, cx));
        let overview = cx.new(|cx| OverviewTab::new(session.clone(), cx));
        let tree = cx.new(|cx| TreeTab::new(session.clone(), window, cx));
        let skills = cx.new(|cx| SkillsTab::new(session.clone(), window, cx));
        let items = cx.new(|cx| ItemsTab::new(session.clone(), tree.clone(), window, cx));
        let craft = cx.new(|cx| CraftTab::new(session.clone(), window, cx));
        let config = cx.new(|cx| ConfigTab::new(session.clone(), window, cx));
        let calcs_overlays = cx.new(|cx| CalcsOverlays::new(session.clone(), cx));
        let calcs = cx.new(|cx| CalcsTab::new(session.clone(), calcs_overlays.clone(), window, cx));
        let notes = cx.new(|cx| NotesTab::new(session.clone(), window, cx));
        let party = cx.new(|cx| PartyTab::new(session.clone(), window, cx));
        let compare = cx
            .new(|cx| CompareTab::new(session.clone(), sidebar.clone(), tree.clone(), window, cx));
        let opened_link = cx.new(|cx| OpenedLinkImport::new(session.clone(), window, cx));
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);

        let mut subscriptions = Self::subscribe_shell_views(
            &header,
            &sidebar,
            &tree,
            &compare,
            &opened_link,
            window,
            cx,
        );
        subscriptions.push(
            cx.subscribe_in(&overview, window, |this, _, event, window, cx| {
                this.on_overview_event(event, window, cx);
            }),
        );
        subscriptions.push(cx.subscribe_in(
            &items,
            window,
            |this, _, event: &OpenInCraft, window, cx| {
                this.select_tool(ToolId::Crafting, window, cx);
                this.craft
                    .update(cx, |craft, cx| craft.take_build_item(event.0, cx));
            },
        ));
        subscriptions.extend(Self::subscribe_calcs(&calcs, &calcs_overlays, window, cx));
        subscriptions.extend(Self::observe_child_views(
            &config, &skills, &items, &craft, &compare, cx,
        ));
        subscriptions.extend(Self::observe_session(&session, window, cx));
        let atlas = tools::atlas::new_atlas_tool(&session, &mut subscriptions, window, cx);
        subscriptions.extend(Self::observe_window(window, cx));

        Self::guard_window_close(window, cx);

        let page_game = session.read(cx).active_game();
        let page_rail_expanded = session.read(cx).build_session().page_rail_expanded();
        let mut app = Self {
            session,
            window_tabs,
            header,
            sidebar,
            overview,
            tree,
            skills,
            items,
            craft,
            notes,
            config,
            calcs,
            party,
            compare,
            opened_link,
            active_tool: ToolId::Builds,
            builds_home: None,
            atlas,
            page_game,
            other_page: GamePage::new(),
            active_tab: None,
            open_page: None,
            tab_focus: None,
            alloc_mode: 0,
            about_open: false,
            page_rail_expanded,
            update_button: UpdateButton::current(cx),
            pending_class_change: None,
            pending_guard: None,
            guard_save_queue: VecDeque::new(),
            crash: None,
            dialogs: DialogHost::default(),
            close_guard: CloseGuard::default(),
            window_title: String::new(),
            agent_toast: None,
            focus_handle,
            _subscriptions: subscriptions,
        };
        app.sync_with_session(window, cx);
        app.take_crash(window, cx);
        app
    }

    /// Follows the session: the page and the Atlas tree of the active game, the first page, and the
    /// window title.
    fn sync_with_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let game = self.session.read(cx).active_game();
        self.follow_game(cx);
        self.sync_startup_page(window, cx);
        self.start_atlas_tree(cx);
        self.sync_window_title(window, cx);
        let glossary = self.session.read(cx).build_session().keywords(game).ok();
        keywords::set_glossary(window, glossary, cx);
    }

    fn subscribe_shell_views(
        header: &Entity<HeaderView>,
        sidebar: &Entity<SidebarPanel>,
        tree: &Entity<TreeTab>,
        compare: &Entity<CompareTab>,
        opened_link: &Entity<OpenedLinkImport>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Subscription> {
        vec![
            cx.subscribe_in(header, window, Self::on_header_event),
            cx.subscribe_in(sidebar, window, |this, _, event, window, cx| {
                this.on_sidebar_event(event.clone(), window, cx);
            }),
            cx.subscribe(tree, |this, _, event, cx| this.on_tree_event(event, cx)),
            cx.subscribe(compare, |this, _, event, cx| this.on_tree_event(event, cx)),
            cx.subscribe(
                opened_link,
                |this, _, event: &OpenedLinkEvent, cx| match event {
                    OpenedLinkEvent::Import(request) => {
                        this.open_protocol_link(request.clone(), cx);
                    }
                },
            ),
        ]
    }

    fn subscribe_calcs(
        calcs: &Entity<CalcsTab>,
        overlays: &Entity<CalcsOverlays>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> [Subscription; 3] {
        [
            cx.subscribe_in(
                calcs,
                window,
                |this, _, event: &OpenMonsterLibrary, window, cx| {
                    this.open_monster_library(event.0, window, cx);
                },
            ),
            cx.subscribe(calcs, |this, _, event: &JumpToNode, cx| {
                this.jump_to_passive_node(event.0, cx);
            }),
            cx.subscribe(overlays, |this, _, event: &JumpToNode, cx| {
                this.jump_to_passive_node(event.0, cx);
            }),
        ]
    }

    fn jump_to_passive_node(&mut self, node_id: u32, cx: &mut Context<Self>) {
        self.select_tab(TabId::Tree, cx);
        self.tree
            .update(cx, |tree, cx| tree.focus_node(node_id, cx));
    }
    fn observe_child_views(
        config: &Entity<ConfigTab>,
        skills: &Entity<SkillsTab>,
        items: &Entity<ItemsTab>,
        craft: &Entity<CraftTab>,
        compare: &Entity<CompareTab>,
        cx: &mut Context<Self>,
    ) -> [Subscription; 7] {
        [
            cx.observe(config, |_, _, cx| cx.notify()),
            cx.observe(skills, |_, _, cx| cx.notify()),
            cx.observe(items, |_, _, cx| cx.notify()),
            cx.observe(craft, |_, _, cx| cx.notify()),
            cx.observe(compare, |_, _, cx| cx.notify()),
            cx.observe_global::<Toasts>(|_, cx| cx.notify()),
            Self::observe_updates(cx),
        ]
    }

    /// Handles the events of the session and follows its changes.
    fn observe_session(
        session: &Entity<SessionController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> [Subscription; 2] {
        [
            cx.subscribe_in(session, window, |this, _, event, window, cx| {
                this.on_session_event(*event, window, cx);
            }),
            cx.observe_in(session, window, |this, _, window, cx| {
                this.sync_with_session(window, cx);
                cx.notify();
            }),
        ]
    }

    /// Keeps the focus in the window, the state of the Ctrl key for a macOS Ctrl+click, and the
    /// state of the Alt key for the keyword popups, and shows the pending errors when the window is
    /// active.
    fn observe_window(window: &mut Window, cx: &mut Context<Self>) -> [Subscription; 3] {
        [
            cx.observe_global_in::<PendingCrashes>(window, |this, window, cx| {
                this.take_crash(window, cx);
            }),
            cx.observe_window_activation(window, |this, window, cx| {
                crate::widgets::input::pointer::track_activation(window, cx);
                keywords::track_activation(window, cx);
                this.take_crash(window, cx);
            }),
            cx.on_focus_lost(window, Self::restore_lost_focus),
        ]
    }

    /// Default focus target when no control holds focus: the home page of the active tool while
    /// it shows, else the shell root.
    pub(super) fn default_focus_handle(&self, cx: &App) -> FocusHandle {
        if self.has_open_modal(cx) {
            return self.focus_handle.clone();
        }
        let home = match self.active_tool {
            ToolId::Builds => self
                .builds_home
                .as_ref()
                .map(|(home, _)| home.focus_handle(cx)),
            ToolId::Atlas => self
                .atlas
                .home
                .as_ref()
                .map(|(home, _)| home.focus_handle(cx)),
            ToolId::Crafting => None,
        };
        home.unwrap_or_else(|| self.focus_handle.clone())
    }

    /// Without focus, no key context matches and the keys do nothing. Focus the nearest drawn
    /// ancestor of the lost focus, which keeps an open dialog focused, else the shell or active
    /// home page. A popup that a later frame draws keeps its focus.
    fn restore_lost_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if window.focused(cx).is_some() {
            return;
        }
        let target = window
            .focus_lost_restore_target(cx)
            .unwrap_or_else(|| self.default_focus_handle(cx));
        // GPUI does not redraw for a focus change in this listener; without a redraw, the drawn
        // frame keeps no focus and misses the next loss.
        window.defer(cx, move |window, cx| window.focus(&target, cx));
    }

    /// The shell root with the listeners of the tabs, the window, the Ctrl key state, and the
    /// keyword popups.
    fn route_window_events(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let root = div()
            .id("pobrs-shell")
            .key_context(self.key_context())
            .track_focus(&self.focus_handle)
            .on_modifiers_changed(|event, _, cx| {
                crate::widgets::input::pointer::track_modifiers(event, cx);
            });
        let root = keywords::route_events(root);
        let root = self.route_tree_events(root, cx);
        let root = self.route_items_events(root, cx);
        let root = self.route_page_events(root, cx);
        #[cfg(target_os = "macos")]
        let root = crate::windows::native_tabs::handle_actions(root);
        #[cfg(target_os = "macos")]
        let root = crate::windows::menus::handle_window_actions(root, cx);
        #[cfg(not(target_os = "macos"))]
        let root = crate::widgets::input::key_repeat::end_on_release(root);
        root
    }

    /// Session controller entity of the window.
    #[must_use]
    pub const fn session(&self) -> &Entity<SessionController> {
        &self.session
    }

    /// Left sidebar panel entity.
    #[must_use]
    pub const fn sidebar(&self) -> &Entity<SidebarPanel> {
        &self.sidebar
    }

    /// Top header view entity.
    #[must_use]
    pub const fn header(&self) -> &Entity<HeaderView> {
        &self.header
    }

    /// Tree tab view entity.
    #[must_use]
    pub const fn tree_tab(&self) -> &Entity<TreeTab> {
        &self.tree
    }

    /// Currently active workspace tab, if any tab is registered.
    #[must_use]
    pub const fn active_tab(&self) -> Option<TabId> {
        self.active_tab
    }

    /// Active `PoE` 2 passive allocation mode (`0` = Main, `1..=3` = Weapon Set).
    #[must_use]
    pub const fn alloc_mode(&self) -> u32 {
        self.alloc_mode
    }

    /// Whether the unsaved-changes confirmation modal is currently open.
    #[must_use]
    pub const fn is_unsaved_prompt_open(&self) -> bool {
        self.pending_guard.is_some()
    }

    /// Whether the class-change confirmation modal is currently open.
    #[must_use]
    pub const fn is_class_change_open(&self) -> bool {
        self.pending_class_change.is_some()
    }

    /// Whether the About modal is currently open.
    #[must_use]
    pub const fn is_about_open(&self) -> bool {
        self.about_open
    }

    /// Whether any modal dialog of the shell or a tab is currently open.
    #[must_use]
    pub fn has_open_modal(&self, cx: &App) -> bool {
        self.about_open
            || self.crash.is_some()
            || self.pending_class_change.is_some()
            || self.pending_guard.is_some()
            || self.session.read(cx).conversion_prompt().is_some()
            || self.dialogs.is_open()
            || self.tree.read(cx).has_open_modal()
            || self.config.read(cx).has_open_modal(cx)
            || self.skills.read(cx).has_open_modal(cx)
            || self.items.read(cx).has_open_modal(cx)
            || self.craft.read(cx).has_open_modal(cx)
            || self.header.read(cx).share().read(cx).has_dialog(cx)
            || self.is_confirming_import(cx)
            || self.compare.read(cx).has_open_modal(cx)
            || self.atlas.workspace.read(cx).has_open_modal()
    }
}

impl Focusable for DesktopApp {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for DesktopApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(handle) = self.tab_focus.take() {
            if !self.has_open_modal(cx) {
                window.defer(cx, move |window, cx| window.focus(&handle, cx));
            }
        } else if window.focused(cx).is_none() {
            // A focused control that goes away, such as the Cancel button of the display item,
            // leaves no focus and no focus-out event; the shell shortcuts need the root focus.
            let target = self.default_focus_handle(cx);
            window.defer(cx, move |window, cx| {
                if window.focused(cx).is_none() {
                    window.focus(&target, cx);
                }
            });
        }
        self.sync_window_title(window, cx);
        self.sync_header_subject(cx);
        let mut tab_dialogs = self.tree_dialogs(cx);
        tab_dialogs.extend(self.items_dialogs(cx));
        tab_dialogs.extend(self.atlas_dialog(cx));
        let root = self.route_window_events(cx);
        let theme = Theme::get(cx);
        root.flex()
            .flex_col()
            .size_full()
            .bg(theme.colors.background)
            .text_color(theme.colors.text)
            .font_family(theme.text.family.clone())
            .font_features(theme.text.features.clone())
            .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
            .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
            .on_action(cx.listener(Self::handle_paste_object))
            .on_action(cx.listener(Self::handle_undo))
            .on_action(cx.listener(Self::handle_redo))
            .when(self.active_tool != ToolId::Crafting, |root| {
                root.on_action(cx.listener(Self::handle_focus_search))
                    .on_action(cx.listener(Self::handle_copy_object))
                    .on_action(cx.listener(Self::handle_save))
                    .on_action(cx.listener(Self::handle_save_as))
            })
            .on_action(cx.listener(Self::handle_open_build_list))
            .on_action(cx.listener(Self::handle_select_page))
            .on_action(cx.listener(Self::handle_toggle_page_rail))
            .on_action(cx.listener(Self::handle_pin_stats))
            .on_action(cx.listener(Self::handle_import_build))
            .on_action(cx.listener(Self::handle_share_build))
            .on_action(cx.listener(Self::handle_connect_agent))
            .on_action(cx.listener(Self::handle_close_build))
            .on_action(cx.listener(Self::handle_dismiss_popover))
            .on_action(cx.listener(Self::handle_toggle_about))
            .on_action(cx.listener(Self::handle_toggle_quick_switcher))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    if window.focused(cx).is_none() {
                        let target = this.default_focus_handle(cx);
                        window.focus(&target, cx);
                    }
                }),
            )
            .child(self.window_tabs.clone())
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.render_games(cx))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(self.header.clone())
                            .child(
                                div()
                                    .flex()
                                    .flex_1()
                                    .min_h_0()
                                    .child(self.render_pages(cx))
                                    .child(self.render_active_tool(cx)),
                            ),
                    ),
            )
            .when(
                self.active_tool == ToolId::Builds
                    && !self.has_open_modal(cx)
                    && !self.is_builds_home_open(),
                |root| root.child(self.calcs.read(cx).overlays().clone()),
            )
            .child(ToastStack::new("toasts").w(px(TOAST_WIDTH_PX)))
            .child(KeywordOverlay)
            .child(self.render_modals(tab_dialogs, cx))
    }
}
