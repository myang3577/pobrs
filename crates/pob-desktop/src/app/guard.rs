//! Unsaved-build confirmation for window close, quit, and build replacement.

use std::sync::Arc;

use gpui::{Context, Entity, Window};
use pob_core::Game;
use pob_workbench::settings::{CloseGuard, ClosePrompt};

use super::DesktopApp;
use crate::tabs::import::ImportRequest;
use crate::workbench::WorkbenchStore;

pub(super) enum PendingGuard {
    CloseWindow(ClosePrompt),
    QuitApp(ClosePrompt),
    SwitchGame(Game),
    NewBuild(Game),
    Import(ImportRequest),
}

impl DesktopApp {
    pub(super) fn guard_window_close(
        store: &Entity<WorkbenchStore>,
        close_guard: &Arc<CloseGuard>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Intercept native window close button when the active build has unsaved changes.
        let app_weak = cx.entity().downgrade();
        let guard_ref = Arc::clone(close_guard);
        let store_ref = store.clone();
        window.on_window_should_close(cx, move |_, cx| {
            if !guard_ref.must_prompt_for_dirty(store_ref.read(cx).is_dirty()) {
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
                PendingGuard::SwitchGame(_)
                | PendingGuard::NewBuild(_)
                | PendingGuard::Import(_) => {}
            }
            cx.notify();
        }
    }

    /// Requests a guarded application quit, prompting when the active build has unsaved changes.
    pub fn request_quit(&mut self, cx: &mut Context<Self>) {
        if !self
            .close_guard
            .must_prompt_for_dirty(self.store.read(cx).is_dirty())
        {
            cx.quit();
            return;
        }
        if let Some(prompt) = self.close_guard.open_prompt() {
            self.pending_guard = Some(PendingGuard::QuitApp(prompt));
            cx.notify();
        }
    }

    /// Requests closing the active build and starting a fresh clean build for the active game.
    pub fn request_close_build(&mut self, cx: &mut Context<Self>) {
        let game = self.store.read(cx).active_game();
        if self.store.read(cx).is_dirty() {
            self.pending_guard = Some(PendingGuard::NewBuild(game));
            cx.notify();
            return;
        }
        self.store.update(cx, |store, cx| store.new_build(game, cx));
    }

    /// Saves the active build, then completes the pending operation on success.
    pub fn save_and_complete_guard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let window_handle = window.window_handle();
        let app_weak = cx.entity().downgrade();
        self.store.update(cx, |store, cx| {
            store.save_active_build(
                Some(move |saved: bool, cx: &mut Context<WorkbenchStore>| {
                    cx.defer(move |cx| {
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
            PendingGuard::NewBuild(game) => {
                self.store.update(cx, |store, cx| store.new_build(game, cx));
            }
            PendingGuard::Import(request) => {
                self.store.update(cx, |store, cx| {
                    store.import_build(request.code, request.target, request.import_link, cx);
                });
            }
        }
        cx.notify();
    }
}
