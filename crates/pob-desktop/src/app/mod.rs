//! Root desktop shell view: rails, header, sidebar, active workspace area, shortcuts, and close
//! guard.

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
mod toasts;
mod tools;

use std::collections::VecDeque;

use gpui::{
    App, Context, Div, Entity, FocusHandle, Focusable, IntoElement, MouseButton,
    NavigationDirection, Render, Stateful, Subscription, Task, Window, div, prelude::*, px,
};
use pob_core::Game;
use pob_session::settings::CloseGuard;

use guard::PendingGuard;
use rail::UpdateButton;
use rubigo::{FocusNext, FocusPrevious, Theme, ToastId, ToastStack, Toasts};
use title::Frame;
pub use tools::documents::Documents;
use tools::game_page::GamePage;
use tools::history::History;

use crate::atlas::AtlasTool;
use crate::dialogs::host::DialogHost;
use crate::dialogs::unsaved_changes::DirtyDocument;
use crate::header::{HeaderView, PendingClassChange};
use crate::home::builds::BuildsHome;
use crate::home::builds::import::opened_link::{OpenedLinkEvent, OpenedLinkImport};
use crate::home::database::DatabasePage;
use crate::rail::{ToolId, View};
use crate::session::SessionController;
use crate::sidebar::SidebarPanel;
use crate::tabs::TabId;
use crate::tabs::calcs::{CalcsOverlays, CalcsTab, JumpToNode, OpenMonsterLibrary};
use crate::tabs::compare::CompareTab;
use crate::tabs::config::ConfigTab;
use crate::tabs::items::ItemsTab;
use crate::tabs::notes::NotesTab;
use crate::tabs::party::PartyTab;
use crate::tabs::skills::SkillsTab;
use crate::tabs::tree::TreeTab;
use crate::widgets::input::lost_focus::restore_lost_focus;
use crate::widgets::keywords::{self, KeywordOverlay};
use crate::windows::crash::{CrashReport, PendingCrashes};
#[cfg(any(target_os = "macos", target_os = "windows"))]
use crate::windows::overlay::page::OverlayPage;
use crate::windows::window_tabs::WindowTabBar;

/// The width of the toasts at the bottom left, as upstream `ToastNotification`.
const TOAST_WIDTH_PX: f32 = 312.;

/// Root view of the `pobrs` GPUI desktop application.
pub struct DesktopApp {
    session: Entity<SessionController>,
    frame: Frame,
    header: Entity<HeaderView>,
    sidebar: Entity<SidebarPanel>,
    tree: Entity<TreeTab>,
    skills: Entity<SkillsTab>,
    items: Entity<ItemsTab>,
    notes: Entity<NotesTab>,
    config: Entity<ConfigTab>,
    calcs: Entity<CalcsTab>,
    party: Entity<PartyTab>,
    compare: Entity<CompareTab>,
    opened_link: Entity<OpenedLinkImport>,
    /// What the window shows beside the rail.
    view: View,
    builds_home: Option<(Entity<BuildsHome>, Subscription)>,
    atlas: AtlasTool,
    /// The database, after the user opened it the first time.
    database_page: Option<Entity<DatabasePage>>,
    /// The page of the overlay, after the user opened it the first time.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    overlay_page: Option<Entity<OverlayPage>>,
    /// The game whose page the window shows. It follows the active game of `session`.
    page_game: Game,
    /// The page of the other game.
    other_page: GamePage,
    active_tab: Option<TabId>,
    /// The places that Back and Forward show.
    history: History,
    /// The focus target of a newly selected tab, applied after the next frame draws the tab.
    tab_focus: Option<FocusHandle>,
    alloc_mode: u32,
    about_open: bool,
    /// The update button of the rail.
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
    /// The toast of the last notice or agent change of this window, and its auto-dismiss timer.
    toast: Option<(ToastId, Task<()>)>,
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl DesktopApp {
    /// Creates the desktop shell for `documents` and registers the window close guard.
    pub fn new(documents: Documents, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let tabs = cx.new(|cx| WindowTabBar::new(window, cx));
        Self::guard_window_close(window, cx);
        Self::in_frame(Frame::Window(tabs), documents, window, cx)
    }

    fn in_frame(
        frame: Frame,
        documents: Documents,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let Documents {
            session,
            atlas: atlas_controller,
        } = documents;
        let header = cx.new(|cx| HeaderView::new(session.clone(), window, cx));
        let sidebar = cx.new(|cx| SidebarPanel::new(session.clone(), window, cx));
        let tree = cx.new(|cx| TreeTab::new(session.clone(), window, cx));
        let skills = cx.new(|cx| SkillsTab::new(session.clone(), window, cx));
        let items = cx.new(|cx| ItemsTab::new(session.clone(), tree.clone(), window, cx));
        let config = cx.new(|cx| ConfigTab::new(session.clone(), window, cx));
        let calcs_overlays = cx.new(|_| CalcsOverlays::new(session.clone()));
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
        subscriptions.extend(Self::subscribe_calcs(&calcs, &calcs_overlays, window, cx));
        subscriptions.extend(Self::observe_child_views(
            &config, &skills, &items, &compare, cx,
        ));
        subscriptions.extend(Self::observe_session(&session, window, cx));
        let build_session = session.read(cx).build_session().clone();
        crate::atlas::panel::restore(&build_session, cx);
        rail::expanded::restore(&build_session, cx);
        let atlas = tools::atlas::new_atlas_tool(atlas_controller, &mut subscriptions, window, cx);
        subscriptions.extend(Self::observe_window(window, cx));
        subscriptions.push(cx.observe_self(Self::record_place));

        let page_game = session.read(cx).active_game();
        let mut app = Self {
            session,
            frame,
            header,
            sidebar,
            tree,
            skills,
            items,
            notes,
            config,
            calcs,
            party,
            compare,
            opened_link,
            view: View::Tool(ToolId::Builds),
            builds_home: None,
            atlas,
            database_page: None,
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            overlay_page: None,
            page_game,
            other_page: GamePage::new(),
            active_tab: None,
            history: History::default(),
            tab_focus: None,
            alloc_mode: 0,
            about_open: false,
            update_button: UpdateButton::current(cx),
            pending_class_change: None,
            pending_guard: None,
            guard_save_queue: VecDeque::new(),
            crash: None,
            dialogs: DialogHost::default(),
            close_guard: CloseGuard::default(),
            window_title: String::new(),
            toast: None,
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
        compare: &Entity<CompareTab>,
        cx: &mut Context<Self>,
    ) -> [Subscription; 7] {
        [
            cx.observe(config, |_, _, cx| cx.notify()),
            cx.observe(skills, |_, _, cx| cx.notify()),
            cx.observe(items, |_, _, cx| cx.notify()),
            cx.observe(compare, |_, _, cx| cx.notify()),
            cx.observe_global::<Toasts>(|_, cx| cx.notify()),
            rail::expanded::observe(cx),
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
                this.show_notice(window, cx);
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
            cx.on_focus_lost(window, |this, window, cx| {
                restore_lost_focus(|cx| this.default_focus_handle(cx), window, cx);
            }),
        ]
    }

    /// Default focus target when no control holds focus: the home page of the active tool or
    /// the database while it shows, else the shell root.
    pub(super) fn default_focus_handle(&self, cx: &App) -> FocusHandle {
        if self.has_open_modal(cx) {
            return self.focus_handle.clone();
        }
        let home = match self.view {
            View::Tool(ToolId::Builds) => self
                .builds_home
                .as_ref()
                .map(|(home, _)| home.focus_handle(cx)),
            View::Tool(ToolId::Atlas) => self
                .atlas
                .home
                .as_ref()
                .map(|(home, _)| home.focus_handle(cx)),
            View::Database => self
                .database_page
                .as_ref()
                .map(|page| page.focus_handle(cx)),
            View::Overlay => None,
        };
        home.unwrap_or_else(|| self.focus_handle.clone())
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
        let root = if self.frame.is_window() {
            let root = crate::windows::native_tabs::handle_actions(root);
            crate::windows::menus::handle_window_actions(root, cx)
        } else {
            root
        };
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
            .on_action(cx.listener(Self::handle_focus_search))
            .on_action(cx.listener(Self::handle_copy_object))
            .on_action(cx.listener(Self::handle_paste_object))
            .on_action(cx.listener(Self::handle_undo))
            .on_action(cx.listener(Self::handle_redo))
            .on_action(cx.listener(Self::handle_save))
            .on_action(cx.listener(Self::handle_save_as))
            .on_action(cx.listener(Self::handle_open_build_list))
            .on_action(cx.listener(Self::handle_select_page))
            .on_action(cx.listener(Self::handle_go_back))
            .on_action(cx.listener(Self::handle_go_forward))
            .on_action(cx.listener(Self::handle_toggle_sidebar))
            .on_action(cx.listener(Self::handle_pin_stats))
            .on_action(cx.listener(Self::handle_import_build))
            .on_action(cx.listener(Self::handle_share_build))
            .on_action(cx.listener(Self::handle_connect_agent))
            .on_action(cx.listener(Self::handle_close_build))
            .on_action(cx.listener(Self::handle_dismiss_popover))
            .on_action(cx.listener(Self::handle_toggle_about))
            .on_action(cx.listener(Self::handle_toggle_quick_switcher))
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Back),
                cx.listener(|this, _, window, cx| this.go(NavigationDirection::Back, window, cx)),
            )
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Forward),
                cx.listener(|this, _, window, cx| {
                    this.go(NavigationDirection::Forward, window, cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    if window.focused(cx).is_none() {
                        let target = this.default_focus_handle(cx);
                        window.focus(&target, cx);
                    }
                }),
            )
            .child(self.frame.bar())
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.render_rail(cx))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(self.header.clone())
                            .child(self.render_active_tool(cx)),
                    ),
            )
            .when(
                self.active_tool() == Some(ToolId::Builds)
                    && !self.has_open_modal(cx)
                    && !self.is_builds_home_open(),
                |root| root.child(self.calcs.read(cx).overlays().clone()),
            )
            .child(ToastStack::new("toasts").w(px(TOAST_WIDTH_PX)))
            .child(KeywordOverlay)
            .child(self.render_modals(tab_dialogs, cx))
    }
}
