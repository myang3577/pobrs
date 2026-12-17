//! Root desktop shell view: header, sidebar, active workspace area, shortcuts, and close guard.

mod guard;
mod modals;
mod status;
mod tabs;

use std::sync::Arc;

use gpui::{
    App, Context, Entity, FocusHandle, Focusable, IntoElement, MouseButton, Render, Subscription,
    Window, div, prelude::*,
};
use pob_workbench::settings::CloseGuard;

use guard::PendingGuard;
use rubigo::{FocusNext, FocusPrevious, Theme};

use crate::actions::{
    CloseBuild, DismissPopover, OpenImport, Quit, Redo, SHELL_CONTEXT, Save, SelectTab1,
    SelectTab2, SelectTab3, SelectTab4, SelectTab5, SelectTab6, SelectTab7, Undo,
};
use crate::header::{HeaderEvent, HeaderView, PendingClassChange};
use crate::sidebar::{SidebarEvent, SidebarView};
use crate::tabs::TabId;
use crate::tabs::import::opened_link::{OpenedLinkEvent, OpenedLinkImport};
use crate::tabs::import::{ImportTab, ImportTabEvent};
use crate::tabs::notes::NotesTab;
use crate::tabs::tree::{TreeTab, TreeTabEvent};
use crate::workbench::{WorkbenchEvent, WorkbenchStore};

const DEFAULT_WEAPON_SET_COUNT: u32 = 2;

/// Registers the global [`Quit`] handler so `Cmd-Q`, `Ctrl-Q`, and the macOS Quit menu item run
/// the active shell's unsaved-changes guard regardless of keyboard focus.
pub fn register_quit_handler(cx: &mut App) {
    cx.on_action(|_: &Quit, cx| {
        let desktop_windows: Vec<_> = cx
            .windows()
            .into_iter()
            .filter_map(|handle| handle.downcast::<DesktopApp>())
            .collect();
        if desktop_windows.is_empty() {
            cx.quit();
            return;
        }
        for handle in desktop_windows {
            let _ = handle.update(cx, |app, _, cx| {
                app.request_quit(cx);
            });
        }
    });
}

/// Root view of the `pobrs` GPUI desktop application.
pub struct DesktopApp {
    store: Entity<WorkbenchStore>,
    header: Entity<HeaderView>,
    sidebar: Entity<SidebarView>,
    tree: Entity<TreeTab>,
    import: Entity<ImportTab>,
    notes: Entity<NotesTab>,
    opened_link: Entity<OpenedLinkImport>,
    active_tab: Option<TabId>,
    /// The focus target of a newly selected tab, applied after the next frame draws the tab.
    tab_focus: Option<FocusHandle>,
    startup_tab_pending: bool,
    alloc_mode: u32,
    about_open: bool,
    pending_class_change: Option<PendingClassChange>,
    pending_guard: Option<PendingGuard>,
    close_guard: Arc<CloseGuard>,
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl DesktopApp {
    /// Creates the desktop shell bound to `store` and registers the window close guard.
    pub fn new(store: Entity<WorkbenchStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let header = cx.new(|cx| HeaderView::new(store.clone(), window, cx));
        let sidebar = cx.new(|cx| SidebarView::new(store.clone(), window, cx));
        let tree = cx.new(|cx| TreeTab::new(store.clone(), window, cx));
        let import = cx.new(|cx| ImportTab::new(store.clone(), window, cx));
        let notes = cx.new(|cx| NotesTab::new(store.clone(), window, cx));
        let opened_link = cx.new(|cx| OpenedLinkImport::new(store.clone(), window, cx));
        let close_guard = Arc::new(CloseGuard::default());
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);

        let subscriptions = vec![
            cx.subscribe(&store, |this, _, event, cx| {
                this.on_workbench_event(*event, cx);
            }),
            cx.observe(&store, |this, _, cx| {
                this.sync_startup_tab(cx);
                cx.notify();
            }),
            cx.subscribe(&header, Self::on_header_event),
            cx.subscribe(&sidebar, |this, _, event, cx| {
                this.on_sidebar_event(*event, cx);
            }),
            cx.subscribe(&tree, |this, _, event, cx| {
                this.on_tree_event(event, cx);
            }),
            cx.subscribe(&import, |this, _, event: &ImportTabEvent, cx| match event {
                ImportTabEvent::Import(request) => this.request_import(request.clone(), cx),
            }),
            cx.subscribe(
                &opened_link,
                |this, _, event: &OpenedLinkEvent, cx| match event {
                    OpenedLinkEvent::Import(request) => this.request_import(request.clone(), cx),
                },
            ),
            cx.observe(&import, |_, _, cx| cx.notify()),
            cx.observe(&opened_link, |_, _, cx| cx.notify()),
            cx.on_focus_out(&focus_handle, window, |this, _, window, cx| {
                if window.focused(cx).is_none() {
                    window.focus(&this.focus_handle, cx);
                }
            }),
        ];

        Self::guard_window_close(&store, &close_guard, window, cx);

        let mut app = Self {
            store,
            header,
            sidebar,
            tree,
            import,
            notes,
            opened_link,
            active_tab: None,
            tab_focus: None,
            startup_tab_pending: true,
            alloc_mode: 0,
            about_open: false,
            pending_class_change: None,
            pending_guard: None,
            close_guard,
            focus_handle,
            _subscriptions: subscriptions,
        };
        app.sync_startup_tab(cx);
        app
    }

    /// Underlying workbench state store.
    #[must_use]
    pub const fn store(&self) -> &Entity<WorkbenchStore> {
        &self.store
    }

    /// Left sidebar view entity.
    #[must_use]
    pub const fn sidebar(&self) -> &Entity<SidebarView> {
        &self.sidebar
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

    #[cfg(test)]
    pub(crate) const fn tree(&self) -> &Entity<TreeTab> {
        &self.tree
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
            || self.pending_class_change.is_some()
            || self.pending_guard.is_some()
            || self.import.read(cx).has_dialog(cx)
            || self.opened_link.read(cx).is_open()
    }

    fn on_workbench_event(&mut self, event: WorkbenchEvent, cx: &mut Context<Self>) {
        match event {
            WorkbenchEvent::BuildReplaced => self.set_alloc_mode(0, cx),
            // Upstream opens the Tree tab after an import that it calculated.
            WorkbenchEvent::Imported { evaluated: true } => self.select_tab(TabId::Tree, cx),
            WorkbenchEvent::Imported { evaluated: false }
            | WorkbenchEvent::Updated
            | WorkbenchEvent::Saved => {}
        }
        cx.notify();
    }

    fn on_header_event(
        &mut self,
        _: Entity<HeaderView>,
        event: &HeaderEvent,
        cx: &mut Context<Self>,
    ) {
        match event {
            HeaderEvent::SwitchGame(game) => self.request_switch_game(*game, cx),
            HeaderEvent::CycleAllocMode => self.cycle_alloc_mode(cx),
            HeaderEvent::RequestClassChange(pending) => {
                self.pending_class_change = Some(pending.clone());
                cx.notify();
            }
            HeaderEvent::OpenImport => {
                if let Some(tab) = TabId::import_tab() {
                    self.select_tab(tab, cx);
                }
            }
        }
    }

    fn on_sidebar_event(&mut self, event: SidebarEvent, cx: &mut Context<Self>) {
        match event {
            SidebarEvent::SelectTab(tab) => self.select_tab(tab, cx),
            SidebarEvent::ToggleAbout => {
                self.about_open = !self.about_open;
                cx.notify();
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
        }
    }

    fn cycle_alloc_mode(&mut self, cx: &mut Context<Self>) {
        let set_count = self
            .store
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
        self.store.update(cx, |store, cx| {
            store.change_class(
                pending.class_name,
                pending.ascendancy_name,
                connect,
                pending.node_id,
                cx,
            );
        });
        cx.notify();
    }

    fn handle_undo(&mut self, _: &Undo, _: &mut Window, cx: &mut Context<Self>) {
        if !self.has_open_modal(cx) {
            self.store.update(cx, WorkbenchStore::undo);
        }
    }

    fn handle_redo(&mut self, _: &Redo, _: &mut Window, cx: &mut Context<Self>) {
        if !self.has_open_modal(cx) {
            self.store.update(cx, WorkbenchStore::redo);
        }
    }

    fn handle_save(&mut self, _: &Save, _: &mut Window, cx: &mut Context<Self>) {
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

    fn handle_quit(&mut self, _: &Quit, _: &mut Window, cx: &mut Context<Self>) {
        self.request_quit(cx);
    }

    fn handle_select_tab_number(&mut self, number: u8, cx: &mut Context<Self>) {
        if !self.has_open_modal(cx)
            && let Some(tab) = TabId::from_shortcut_number(number)
        {
            self.select_tab(tab, cx);
        }
    }

    fn handle_open_import(&mut self, _: &OpenImport, _: &mut Window, cx: &mut Context<Self>) {
        if !self.has_open_modal(cx)
            && let Some(tab) = TabId::import_tab()
        {
            self.select_tab(tab, cx);
            self.tab_focus = Some(self.import.read(cx).import_focus_handle(cx));
        }
    }

    fn handle_close_build(&mut self, _: &CloseBuild, _: &mut Window, cx: &mut Context<Self>) {
        if !self.has_open_modal(cx) {
            self.request_close_build(cx);
        }
    }

    fn handle_dismiss_popover(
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

impl Focusable for DesktopApp {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for DesktopApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(handle) = self.tab_focus.take() {
            window.defer(cx, move |window, cx| window.focus(&handle, cx));
        }
        let theme = Theme::get(cx);
        div()
            .id("pobrs-shell")
            .key_context(SHELL_CONTEXT)
            .track_focus(&self.focus_handle)
            .flex()
            .flex_col()
            .size_full()
            .bg(theme.colors.background)
            .text_color(theme.colors.text)
            .font_family(theme.text.family.clone())
            .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
            .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
            .on_action(cx.listener(Self::handle_undo))
            .on_action(cx.listener(Self::handle_redo))
            .on_action(cx.listener(Self::handle_save))
            .on_action(cx.listener(Self::handle_quit))
            .on_action(cx.listener(Self::handle_close_build))
            .on_action(cx.listener(Self::handle_dismiss_popover))
            .on_action(cx.listener(Self::handle_toggle_about))
            .on_action(cx.listener(Self::handle_open_import))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    if window.focused(cx).is_none() {
                        window.focus(&this.focus_handle, cx);
                    }
                }),
            )
            .on_action(
                cx.listener(|this, _: &SelectTab1, _, cx| this.handle_select_tab_number(1, cx)),
            )
            .on_action(
                cx.listener(|this, _: &SelectTab2, _, cx| this.handle_select_tab_number(2, cx)),
            )
            .on_action(
                cx.listener(|this, _: &SelectTab3, _, cx| this.handle_select_tab_number(3, cx)),
            )
            .on_action(
                cx.listener(|this, _: &SelectTab4, _, cx| this.handle_select_tab_number(4, cx)),
            )
            .on_action(
                cx.listener(|this, _: &SelectTab5, _, cx| this.handle_select_tab_number(5, cx)),
            )
            .on_action(
                cx.listener(|this, _: &SelectTab6, _, cx| this.handle_select_tab_number(6, cx)),
            )
            .on_action(
                cx.listener(|this, _: &SelectTab7, _, cx| this.handle_select_tab_number(7, cx)),
            )
            .child(self.header.clone())
            .child(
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
                            .child(status::render_banners(&self.store, cx))
                            .child(self.render_active_tab(cx)),
                    ),
            )
            .child(self.render_modals(cx))
    }
}
