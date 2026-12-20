//! Root desktop shell view: header, sidebar, active workspace area, shortcuts, and close guard.

mod agent;
mod crash;
mod dialogs;
mod guard;
mod items_routing;
mod modals;
#[cfg(test)]
mod save_tests;
mod shortcuts;
mod status;
mod tabs;
mod title;
mod tree_routing;
mod view_shortcuts;

use gpui::{
    App, Context, Div, Entity, FocusHandle, Focusable, IntoElement, MouseButton, Render, Stateful,
    Subscription, Task, Window, div, prelude::*, px,
};
use pob_session::settings::CloseGuard;

use guard::PendingGuard;
use rubigo::{FocusNext, FocusPrevious, Theme, ToastId, ToastStack, Toasts};

use crate::dialogs::host::DialogHost;
use crate::header::{HeaderEvent, HeaderView, PendingClassChange};
use crate::home::builds::BuildsHome;
use crate::session::{SessionController, SessionEvent};
use crate::sidebar::{SidebarEvent, SidebarPanel};
use crate::tabs::TabId;
use crate::tabs::agent::AgentTab;
use crate::tabs::calcs::{CalcsOverlays, CalcsTab, OpenMonsterLibrary};
use crate::tabs::compare::CompareTab;
use crate::tabs::config::ConfigTab;
use crate::tabs::import::opened_link::{OpenedLinkEvent, OpenedLinkImport};
use crate::tabs::import::{ImportTab, ImportTabEvent};
use crate::tabs::items::ItemsTab;
use crate::tabs::notes::NotesTab;
use crate::tabs::party::PartyTab;
use crate::tabs::skills::SkillsTab;
use crate::tabs::tree::{TreeTab, TreeTabEvent};
use crate::widgets::document_list::ListBanner;
use crate::windows::crash::{CrashReport, PendingCrashes};
use crate::windows::window_tabs::WindowTabBar;

const DEFAULT_WEAPON_SET_COUNT: u32 = 2;

/// The width of the toasts at the bottom left, as upstream `ToastNotification`.
const TOAST_WIDTH_PX: f32 = 312.;

/// Root view of the `pobrs` GPUI desktop application.
pub struct DesktopApp {
    session: Entity<SessionController>,
    window_tabs: Entity<WindowTabBar>,
    header: Entity<HeaderView>,
    sidebar: Entity<SidebarPanel>,
    tree: Entity<TreeTab>,
    skills: Entity<SkillsTab>,
    items: Entity<ItemsTab>,
    import: Entity<ImportTab>,
    notes: Entity<NotesTab>,
    agent: Entity<AgentTab>,
    config: Entity<ConfigTab>,
    calcs: Entity<CalcsTab>,
    party: Entity<PartyTab>,
    compare: Entity<CompareTab>,
    opened_link: Entity<OpenedLinkImport>,
    builds_home: Option<(Entity<BuildsHome>, Subscription)>,
    active_tab: Option<TabId>,
    /// The focus target of a newly selected tab, applied after the next frame draws the tab.
    tab_focus: Option<FocusHandle>,
    startup_tab_pending: bool,
    alloc_mode: u32,
    about_open: bool,
    pending_class_change: Option<PendingClassChange>,
    pending_guard: Option<PendingGuard>,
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
        let tree = cx.new(|cx| TreeTab::new(session.clone(), window, cx));
        let skills = cx.new(|cx| SkillsTab::new(session.clone(), window, cx));
        let items = cx.new(|cx| ItemsTab::new(session.clone(), tree.clone(), window, cx));
        let import = cx.new(|cx| ImportTab::new(session.clone(), window, cx));
        let config = cx.new(|cx| ConfigTab::new(session.clone(), window, cx));
        let calcs_overlays = cx.new(|cx| CalcsOverlays::new(session.clone(), cx));
        let calcs = cx.new(|cx| CalcsTab::new(session.clone(), calcs_overlays, window, cx));
        let notes = cx.new(|cx| NotesTab::new(session.clone(), window, cx));
        let agent = cx.new(|cx| AgentTab::new(session.clone(), cx));
        let party = cx.new(|cx| PartyTab::new(session.clone(), window, cx));
        let compare = cx.new(|cx| CompareTab::new(session.clone(), tree.clone(), window, cx));
        let opened_link = cx.new(|cx| OpenedLinkImport::new(session.clone(), window, cx));
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);

        let mut subscriptions = vec![
            cx.subscribe_in(&header, window, Self::on_header_event),
            cx.subscribe_in(&sidebar, window, |this, _, event, window, cx| {
                this.on_sidebar_event(*event, window, cx);
            }),
            cx.subscribe_in(
                &calcs,
                window,
                |this, _, event: &OpenMonsterLibrary, window, cx| {
                    this.open_monster_library(event.0, window, cx);
                },
            ),
            cx.subscribe(&tree, |this, _, event, cx| {
                this.on_tree_event(event, cx);
            }),
            cx.subscribe(&compare, |this, _, event, cx| {
                this.on_tree_event(event, cx);
            }),
            cx.subscribe(&import, |this, _, event: &ImportTabEvent, cx| match event {
                ImportTabEvent::Import(request) => this.request_import(request.clone(), cx),
                ImportTabEvent::Compared => this.select_tab(TabId::Compare, cx),
            }),
            cx.subscribe(
                &opened_link,
                |this, _, event: &OpenedLinkEvent, cx| match event {
                    OpenedLinkEvent::Import(request) => this.request_import(request.clone(), cx),
                },
            ),
            cx.observe(&config, |_, _, cx| cx.notify()),
            cx.observe(&import, |_, _, cx| cx.notify()),
            cx.observe(&skills, |_, _, cx| cx.notify()),
            cx.observe(&items, |_, _, cx| cx.notify()),
            cx.observe(&compare, |_, _, cx| cx.notify()),
            cx.observe(&opened_link, |_, _, cx| cx.notify()),
            cx.observe_global::<Toasts>(|_, cx| cx.notify()),
            Self::observe_updates(cx),
        ];
        subscriptions.extend(Self::observe_session(&session, window, cx));
        subscriptions.extend(Self::observe_window(window, cx));

        Self::guard_window_close(window, cx);

        let mut app = Self {
            session,
            window_tabs,
            header,
            sidebar,
            tree,
            skills,
            items,
            import,
            notes,
            agent,
            config,
            calcs,
            party,
            compare,
            opened_link,
            builds_home: None,
            active_tab: None,
            tab_focus: None,
            startup_tab_pending: true,
            alloc_mode: 0,
            about_open: false,
            pending_class_change: None,
            pending_guard: None,
            crash: None,
            dialogs: DialogHost::default(),
            close_guard: CloseGuard::default(),
            window_title: String::new(),
            agent_toast: None,
            focus_handle,
            _subscriptions: subscriptions,
        };
        app.sync_startup_tab(cx);
        app.sync_window_title(window, cx);
        app.take_crash(window, cx);
        app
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
                this.sync_startup_tab(cx);
                this.sync_window_title(window, cx);
                cx.notify();
            }),
        ]
    }

    /// Keeps the focus in the window and the state of the Ctrl key for a macOS Ctrl+click, and
    /// shows the pending errors when the window is active.
    fn observe_window(window: &mut Window, cx: &mut Context<Self>) -> [Subscription; 3] {
        [
            cx.observe_global_in::<PendingCrashes>(window, |this, window, cx| {
                this.take_crash(window, cx);
            }),
            cx.observe_window_activation(window, |this, window, cx| {
                crate::widgets::input::pointer::track_activation(window, cx);
                this.take_crash(window, cx);
            }),
            cx.on_focus_lost(window, Self::restore_lost_focus),
        ]
    }

    /// Default focus target when no control holds focus: the Builds home page while it shows,
    /// else the shell root.
    pub(super) fn default_focus_handle(&self, cx: &App) -> FocusHandle {
        if !self.has_open_modal(cx)
            && let Some((home, _)) = &self.builds_home
        {
            return home.focus_handle(cx);
        }
        self.focus_handle.clone()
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

    /// The shell root with the listeners of the tabs, the window, and the Ctrl key state.
    fn route_window_events(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let root = div()
            .id("pobrs-shell")
            .key_context(self.key_context())
            .track_focus(&self.focus_handle)
            .on_modifiers_changed(|event, _, cx| {
                crate::widgets::input::pointer::track_modifiers(event, cx);
            });
        let root = Self::route_tree_events(root, cx);
        let root = self.route_items_events(root, cx);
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
            || self.import.read(cx).has_dialog(cx)
            || self.compare.read(cx).has_open_modal(cx)
            || self.opened_link.read(cx).is_open()
    }

    fn on_session_event(
        &mut self,
        event: SessionEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            SessionEvent::BuildReplaced => self.set_alloc_mode(0, cx),
            // Upstream returns to the build list when a build fails to load.
            SessionEvent::LoadFailed => {
                if let Some(message) = self
                    .session
                    .update(cx, |session, _| session.take_failed_load())
                {
                    let banner = ListBanner {
                        is_error: true,
                        message,
                    };
                    self.open_builds_home(Some(banner), window, cx);
                }
            }
            // Upstream opens the Tree tab after an import that it calculated.
            SessionEvent::Imported { evaluated: true } => self.select_tab(TabId::Tree, cx),
            SessionEvent::Imported { evaluated: false }
            | SessionEvent::Updated
            | SessionEvent::Saved
            | SessionEvent::LibraryChanged => {}
        }
        cx.notify();
    }

    fn on_header_event(
        &mut self,
        _: &Entity<HeaderView>,
        event: &HeaderEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            HeaderEvent::SwitchGame(game) => self.request_switch_game(*game, cx),
            HeaderEvent::CycleAllocMode => self.cycle_alloc_mode(cx),
            HeaderEvent::RequestClassChange(pending) => {
                self.pending_class_change = Some(pending.clone());
                cx.notify();
            }
            HeaderEvent::OpenImport => self.select_tab(TabId::import_tab(), cx),
            HeaderEvent::OpenBuilds => self.open_builds_home(None, window, cx),
            HeaderEvent::Save => self.quick_save(window, cx),
            HeaderEvent::OpenSaveAs => self.open_save_as_dialog(window, cx),
            HeaderEvent::OpenManageLoadouts => self.open_manage_loadouts(cx),
            HeaderEvent::OpenLoadoutsHelp => self.open_loadouts_help(cx),
            HeaderEvent::OpenSimilarBuilds => self.open_similar_builds(window, cx),
        }
    }

    fn on_sidebar_event(
        &mut self,
        event: SidebarEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            SidebarEvent::SelectTab(tab) => self.select_tab(tab, cx),
            SidebarEvent::ToggleAbout => {
                self.about_open = !self.about_open;
                cx.notify();
            }
            SidebarEvent::OpenMonsterLibrary(library) => {
                self.open_monster_library(library, window, cx);
            }
        }
    }

    fn on_tree_event(&mut self, event: &TreeTabEvent, cx: &mut Context<Self>) {
        match event {
            TreeTabEvent::AllocModeChanged(mode) => self.set_alloc_mode(*mode, cx),
            TreeTabEvent::RequestClassChange(pending) => {
                self.pending_class_change = Some(pending.clone());
                cx.notify();
            }
            TreeTabEvent::EditItem(id) => {
                self.select_tab(TabId::Items, cx);
                self.items
                    .update(cx, |items, cx| items.open_build_item(*id, cx));
            }
        }
    }

    fn cycle_alloc_mode(&mut self, cx: &mut Context<Self>) {
        let set_count = self
            .session
            .read(cx)
            .build()
            .and_then(|b| b.allocation_counts.weapon_sets.as_ref())
            .map_or(DEFAULT_WEAPON_SET_COUNT, |ws| {
                u32::try_from(ws.count).unwrap_or(DEFAULT_WEAPON_SET_COUNT)
            });
        let limit = set_count.max(self.alloc_mode) + 1;
        self.set_alloc_mode((self.alloc_mode + 1) % limit, cx);
    }

    fn set_alloc_mode(&mut self, mode: u32, cx: &mut Context<Self>) {
        self.alloc_mode = mode;
        self.tree
            .update(cx, |tree, cx| tree.set_alloc_mode(mode, cx));
        cx.notify();
    }

    pub(super) fn confirm_class_change(&mut self, connect: bool, cx: &mut Context<Self>) {
        let Some(pending) = self.pending_class_change.take() else {
            return;
        };
        self.session.update(cx, |session, cx| {
            session.change_class(
                pending.class_name,
                pending.ascendancy_name,
                connect,
                pending.node_id,
                cx,
            );
        });
        cx.notify();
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
        let mut tab_dialogs = self.tree_dialogs(cx);
        tab_dialogs.extend(self.items_dialogs(cx));
        let root = self.route_window_events(cx);
        let theme = Theme::get(cx);
        root.flex()
            .flex_col()
            .size_full()
            .bg(theme.colors.background)
            .text_color(theme.colors.text)
            .font_family(theme.text.family.clone())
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
            .on_action(cx.listener(Self::handle_close_build))
            .on_action(cx.listener(Self::handle_dismiss_popover))
            .on_action(cx.listener(Self::handle_toggle_about))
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
            .child(self.header.clone())
            .child(if let Some((home, _)) = &self.builds_home {
                home.clone().into_any_element()
            } else {
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.sidebar.clone())
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .flex_col()
                            .min_w_0()
                            .min_h_0()
                            .child(status::render_banners(&self.session, cx))
                            .child(self.render_active_tab(cx)),
                    )
                    .into_any_element()
            })
            .when(
                !self.has_open_modal(cx) && !self.is_builds_home_open(),
                |root| root.child(self.calcs.read(cx).overlays().clone()),
            )
            .child(ToastStack::new("toasts").w(px(TOAST_WIDTH_PX)))
            .child(self.render_modals(tab_dialogs, cx))
    }
}
