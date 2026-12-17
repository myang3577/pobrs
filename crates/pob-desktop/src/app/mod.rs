//! Root desktop shell view: header, sidebar, active workspace area, shortcuts, and close guard.

mod status;

use std::sync::Arc;

use gpui::{
    AnyElement, App, Context, Div, Entity, FocusHandle, Focusable, IntoElement, Render,
    Subscription, Window, div, prelude::*,
};
use pob_core::Game;
use pob_workbench::settings::{CloseGuard, ClosePrompt};
use rubigo::{FocusNext, FocusPrevious, Theme};

use crate::actions::{
    CloseBuild, OpenImport, Quit, Redo, SHELL_CONTEXT, Save, SelectTab1, SelectTab2, SelectTab3,
    SelectTab4, SelectTab5, SelectTab6, SelectTab7, ToggleAbout, Undo,
};
use crate::dialogs::about::render_about_modal;
use crate::dialogs::class_change::render_class_change_modal;
use crate::dialogs::unsaved_changes::{
    ModalCallback, UnsavedModalActions, render_unsaved_changes_modal,
};
use crate::header::{HeaderEvent, HeaderView, PendingClassChange};
use crate::sidebar::{SidebarEvent, SidebarView};
use crate::tabs::TabId;
use crate::tabs::tree::TreeTab;
use crate::workbench::{WorkbenchEvent, WorkbenchStore};

const DEFAULT_WEAPON_SET_COUNT: u32 = 2;

enum PendingGuard {
    CloseWindow(ClosePrompt),
    QuitApp(ClosePrompt),
    SwitchGame(Game),
}

/// Root view of the `pobrs` GPUI desktop application.
pub struct DesktopApp {
    store: Entity<WorkbenchStore>,
    header: Entity<HeaderView>,
    sidebar: Entity<SidebarView>,
    tree: Entity<TreeTab>,
    active_tab: Option<TabId>,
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
        let tree = cx.new(|cx| TreeTab::new(store.clone(), cx));
        let close_guard = Arc::new(CloseGuard::default());
        let focus_handle = cx.focus_handle();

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
        ];

        // Intercept native window close button when the active build has unsaved changes.
        let app_weak = cx.entity().downgrade();
        let guard_ref = Arc::clone(&close_guard);
        let store_ref = store.clone();
        window.on_window_should_close(cx, move |_, cx| {
            let workbench = store_ref.read(cx).workbench().clone();
            if !guard_ref.must_prompt(Some(&workbench)) {
                return true;
            }
            if let Some(prompt) = guard_ref.open_prompt() {
                let _ = app_weak.update(cx, |this, cx| {
                    this.pending_guard = Some(PendingGuard::CloseWindow(prompt));
                    cx.notify();
                });
            }
            false
        });

        let mut app = Self {
            store,
            header,
            sidebar,
            tree,
            active_tab: None,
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

    /// Whether any shell modal dialog is currently open.
    #[must_use]
    pub const fn has_open_modal(&self) -> bool {
        self.about_open || self.pending_class_change.is_some() || self.pending_guard.is_some()
    }

    /// Requests a guarded game switch (matching clicking the other game button in the header).
    pub fn request_switch_game(&mut self, game: Game, cx: &mut Context<Self>) {
        if self.store.read(cx).active_game() == game {
            return;
        }
        if self.store.read(cx).is_dirty() {
            self.pending_guard = Some(PendingGuard::SwitchGame(game));
            cx.notify();
            return;
        }
        self.store
            .update(cx, |store, cx| store.switch_game(game, cx));
    }

    /// Confirms the currently open unsaved-changes dialog with `save = false` (Don't Save).
    pub fn discard_pending_guard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pending) = self.pending_guard.take() else {
            return;
        };
        self.complete_guard(pending, window, cx);
    }

    /// Cancels the currently open unsaved-changes dialog.
    pub fn cancel_pending_guard(&mut self, cx: &mut Context<Self>) {
        if let Some(pending) = self.pending_guard.take() {
            match pending {
                PendingGuard::CloseWindow(prompt) | PendingGuard::QuitApp(prompt) => {
                    prompt.close(false);
                }
                PendingGuard::SwitchGame(_) => {}
            }
            cx.notify();
        }
    }

    fn save_and_complete_guard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let window_handle = window.window_handle();
        let app_weak = cx.entity().downgrade();
        self.store.update(cx, |store, cx| {
            store.save_active_build(
                Some(move |saved: bool, cx: &mut Context<WorkbenchStore>| {
                    let _ = window_handle.update(cx, |_, window, cx| {
                        let _ = app_weak.update(cx, |this, cx| {
                            if saved {
                                if let Some(pending) = this.pending_guard.take() {
                                    this.complete_guard(pending, window, cx);
                                }
                            } else {
                                this.cancel_pending_guard(cx);
                            }
                        });
                    });
                }),
                cx,
            );
        });
    }

    fn complete_guard(
        &mut self,
        pending: PendingGuard,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match pending {
            PendingGuard::CloseWindow(prompt) => {
                prompt.close(true);
                window.remove_window();
            }
            PendingGuard::QuitApp(prompt) => {
                prompt.close(true);
                cx.quit();
            }
            PendingGuard::SwitchGame(game) => {
                self.store
                    .update(cx, |store, cx| store.switch_game(game, cx));
            }
        }
        cx.notify();
    }

    fn sync_startup_tab(&mut self, cx: &mut Context<Self>) {
        if self.active_tab.is_some() {
            return;
        }
        let store = self.store.read(cx);
        let Some(status) = store.status() else {
            return;
        };
        let loaded = status
            .status
            .loaded_games
            .contains(&status.status.active_game);
        if let Some(tab) = TabId::startup_tab(loaded) {
            self.select_tab(tab, cx);
        }
    }

    fn select_tab(&mut self, tab: TabId, cx: &mut Context<Self>) {
        self.active_tab = Some(tab);
        self.sidebar
            .update(cx, |sidebar, cx| sidebar.set_active_tab(Some(tab), cx));
        cx.notify();
    }

    fn on_workbench_event(&mut self, event: WorkbenchEvent, cx: &mut Context<Self>) {
        if event == WorkbenchEvent::BuildReplaced {
            self.set_alloc_mode(0, cx);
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

    fn render_workspace(&self, cx: &Context<Self>) -> AnyElement {
        match self.active_tab {
            Some(TabId::Tree) => self.tree.clone().into_any_element(),
            None => status::render_status_area(&self.store, cx).into_any_element(),
        }
    }

    fn confirm_class_change(&mut self, connect: bool, cx: &mut Context<Self>) {
        let Some(pending) = self.pending_class_change.take() else {
            return;
        };
        self.store.update(cx, |store, cx| {
            store.change_class(pending.class_name, pending.ascendancy_name, connect, cx);
        });
        cx.notify();
    }

    fn handle_undo(&mut self, _: &Undo, _: &mut Window, cx: &mut Context<Self>) {
        if !self.has_open_modal() {
            self.store.update(cx, WorkbenchStore::undo);
        }
    }

    fn handle_redo(&mut self, _: &Redo, _: &mut Window, cx: &mut Context<Self>) {
        if !self.has_open_modal() {
            self.store.update(cx, WorkbenchStore::redo);
        }
    }

    fn handle_save(&mut self, _: &Save, _: &mut Window, cx: &mut Context<Self>) {
        if self.has_open_modal() {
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
        let workbench = self.store.read(cx).workbench().clone();
        if !self.close_guard.must_prompt(Some(&workbench)) {
            cx.quit();
            return;
        }
        if let Some(prompt) = self.close_guard.open_prompt() {
            self.pending_guard = Some(PendingGuard::QuitApp(prompt));
            cx.notify();
        }
    }

    fn handle_toggle_about(&mut self, _: &ToggleAbout, _: &mut Window, cx: &mut Context<Self>) {
        if self.about_open {
            self.about_open = false;
            cx.notify();
        } else if !self.has_open_modal() {
            self.about_open = true;
            cx.notify();
        }
    }

    fn handle_select_tab_number(&mut self, number: u8, cx: &mut Context<Self>) {
        if !self.has_open_modal()
            && let Some(tab) = TabId::from_shortcut_number(number)
        {
            self.select_tab(tab, cx);
        }
    }

    fn handle_open_import(&mut self, _: &OpenImport, _: &mut Window, cx: &mut Context<Self>) {
        if !self.has_open_modal()
            && let Some(tab) = TabId::import_tab()
        {
            self.select_tab(tab, cx);
        }
    }

    fn handle_close_build(&mut self, _: &CloseBuild, _: &mut Window, cx: &mut Context<Self>) {
        if !self.has_open_modal() {
            let game = self.store.read(cx).active_game();
            self.request_switch_game(game, cx);
        }
    }

    fn render_modals(&self, cx: &Context<Self>) -> Div {
        let mut layer = div();
        if self.about_open {
            let version = self.store.read(cx).status().map(|s| s.app_version.clone());
            let app = cx.entity().downgrade();
            layer = layer.child(render_about_modal(
                version.as_deref(),
                move |_, cx| {
                    let _ = app.update(cx, |this, cx| {
                        this.about_open = false;
                        cx.notify();
                    });
                },
                cx,
            ));
        }

        if let Some(pending) = &self.pending_class_change {
            let reset_app = cx.entity().downgrade();
            let connect_app = cx.entity().downgrade();
            let cancel_app = cx.entity().downgrade();
            layer = layer.child(render_class_change_modal(
                &pending.class_name,
                move |_, cx| {
                    let _ = reset_app.update(cx, |this, cx| this.confirm_class_change(false, cx));
                },
                move |_, cx| {
                    let _ = connect_app.update(cx, |this, cx| this.confirm_class_change(true, cx));
                },
                move |_, cx| {
                    let _ = cancel_app.update(cx, |this, cx| {
                        this.pending_class_change = None;
                        cx.notify();
                    });
                },
            ));
        }

        if self.pending_guard.is_some() {
            let (build_name, busy) = {
                let store = self.store.read(cx);
                (
                    store
                        .build()
                        .and_then(|b| b.session.active_build_name.clone()),
                    store.is_busy(),
                )
            };
            let app_save = cx.entity().downgrade();
            let app_discard = cx.entity().downgrade();
            let app_cancel = cx.entity().downgrade();
            let on_save = build_name.is_some().then(|| -> ModalCallback {
                Box::new(move |window, cx| {
                    let _ = app_save.update(cx, |this, cx| {
                        this.save_and_complete_guard(window, cx);
                    });
                })
            });
            layer = layer.child(render_unsaved_changes_modal(
                build_name.as_deref(),
                busy,
                UnsavedModalActions {
                    on_save,
                    on_discard: Box::new(move |window, cx| {
                        let _ = app_discard.update(cx, |this, cx| {
                            this.discard_pending_guard(window, cx);
                        });
                    }),
                    on_cancel: Box::new(move |_, cx| {
                        let _ = app_cancel.update(cx, Self::cancel_pending_guard);
                    }),
                },
            ));
        }

        layer
    }
}

impl Focusable for DesktopApp {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for DesktopApp {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
            .on_action(cx.listener(Self::handle_toggle_about))
            .on_action(cx.listener(Self::handle_open_import))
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
                            .child(self.render_workspace(cx)),
                    ),
            )
            .child(self.render_modals(cx))
    }
}
