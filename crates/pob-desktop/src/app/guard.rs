//! Unsaved-build confirmation for window close, quit, game switch, new or closed build, loading a
//! saved build, and imports.

use std::path::PathBuf;

use gpui::{App, Context, Window};
use pob_core::Game;
use pob_workbench::settings::ClosePrompt;

use super::DesktopApp;
use crate::dialogs::builds::DialogBanner;
use crate::tabs::import::ImportRequest;
use crate::tabs::party::PartyTab;
use crate::workbench::WorkbenchStore;

pub(super) enum PendingGuard {
    CloseWindow(ClosePrompt),
    QuitApp(ClosePrompt),
    SwitchGame(Game),
    NewBuild(Game),
    CloseBuild(Game),
    LoadSaved(String),
    ImportFile(PathBuf),
    Import(ImportRequest),
}

impl DesktopApp {
    pub(super) fn guard_window_close(window: &Window, cx: &Context<Self>) {
        let app_weak = cx.entity().downgrade();
        window.on_window_should_close(cx, move |_, cx| {
            app_weak
                .update(cx, |this, cx| {
                    this.commit_party_draft(cx);
                    if !this
                        .close_guard
                        .must_prompt_for_dirty(this.store.read(cx).has_unsaved_work())
                    {
                        return true;
                    }
                    if let Some(prompt) = this.close_guard.open_prompt() {
                        this.pending_guard = Some(PendingGuard::CloseWindow(prompt));
                        cx.notify();
                    }
                    false
                })
                .unwrap_or(true)
        });
    }

    /// Queues the edit of the focused Party editor, so that the dirty check and a save include it.
    /// Shortcuts and the window close do not move the focus, so the editor does not save on blur.
    pub(super) fn commit_party_draft(&self, cx: &mut Context<Self>) {
        self.party_tab().update(cx, PartyTab::commit_draft);
    }

    /// Requests a guarded game switch (matching clicking the other game button in the header).
    pub fn request_switch_game(&mut self, game: Game, cx: &mut Context<Self>) {
        if self.store.read(cx).active_game() == game {
            return;
        }
        self.commit_party_draft(cx);
        if self.store.read(cx).has_unsaved_work() {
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
                | PendingGuard::CloseBuild(_)
                | PendingGuard::LoadSaved(_)
                | PendingGuard::ImportFile(_)
                | PendingGuard::Import(_) => {}
            }
            cx.notify();
        }
    }

    /// Requests a guarded application quit, prompting when the active build has unsaved changes.
    pub fn request_quit(&mut self, cx: &mut Context<Self>) {
        self.commit_party_draft(cx);
        if !self
            .close_guard
            .must_prompt_for_dirty(self.store.read(cx).has_unsaved_work())
        {
            cx.quit();
            return;
        }
        if let Some(prompt) = self.close_guard.open_prompt() {
            self.pending_guard = Some(PendingGuard::QuitApp(prompt));
            cx.notify();
        }
    }

    /// Requests starting a fresh clean build for the active game (guarded when dirty).
    pub fn request_new_build(&mut self, cx: &mut Context<Self>) {
        self.commit_party_draft(cx);
        let game = self.store.read(cx).active_game();
        if self.store.read(cx).has_unsaved_work() {
            self.pending_guard = Some(PendingGuard::NewBuild(game));
            cx.notify();
            return;
        }
        self.store.update(cx, |store, cx| store.new_build(game, cx));
    }

    /// Requests closing the active build, starting a clean build, and opening `Saved builds`.
    pub fn request_close_build(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.commit_party_draft(cx);
        let game = self.store.read(cx).active_game();
        if self.store.read(cx).has_unsaved_work() {
            self.pending_guard = Some(PendingGuard::CloseBuild(game));
            cx.notify();
            return;
        }
        self.store.update(cx, |store, cx| store.new_build(game, cx));
        self.open_builds_dialog(None, window, cx);
    }

    /// Saves the active build, then completes the pending operation on success. An unnamed build
    /// opens `Saved builds` to name it first.
    pub fn save_and_complete_guard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_named = self
            .store
            .read(cx)
            .build()
            .is_some_and(|b| b.session.active_build_name.is_some());
        if !is_named {
            self.dialogs.open_builds_for_guard(
                self.store.clone(),
                |this: &mut Self| &mut this.dialogs,
                Self::dialog_callbacks(),
                window,
                cx,
            );
            return;
        }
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

    pub(super) fn complete_guard(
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
            PendingGuard::CloseBuild(game) => {
                self.store.update(cx, |store, cx| store.new_build(game, cx));
                self.open_builds_dialog(None, window, cx);
            }
            PendingGuard::LoadSaved(path) => {
                self.store.update(cx, |store, cx| {
                    store.load_saved_build(path, true, |_, _| {}, cx);
                });
            }
            PendingGuard::ImportFile(path) => self.import_guarded_file(path, window, cx),
            PendingGuard::Import(request) => {
                self.store.update(cx, |store, cx| {
                    store.import_build(request.code, request.target, request.import_link, cx);
                });
            }
        }
        cx.notify();
    }

    /// Imports a build file after the guard and reopens `Saved builds` with the result banner.
    fn import_guarded_file(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let window_handle = window.window_handle();
        let app_weak = cx.entity().downgrade();
        self.store.update(cx, |store, cx| {
            store.import_build_file(
                path,
                false,
                move |result, cx: &mut App| {
                    let banner = match result {
                        Ok(message) => DialogBanner {
                            is_error: false,
                            message,
                        },
                        Err(message) => DialogBanner {
                            is_error: true,
                            message,
                        },
                    };
                    let _ = window_handle.update(cx, |_, window, cx| {
                        let _ = app_weak.update(cx, |this, cx| {
                            this.open_builds_dialog(Some(banner), window, cx);
                        });
                    });
                },
                cx,
            );
        });
    }
}
