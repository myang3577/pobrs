//! Unsaved-changes confirmation for window close, quit, game switch, new or closed build, loading a
//! saved build, imports, and new or opened atlas trees.

use std::path::PathBuf;

use gpui::{App, Context, Window};
use pob_core::Game;
use pob_session::settings::ClosePrompt;

use super::DesktopApp;
use crate::dialogs::save_as::SaveAsTarget;
use crate::dialogs::unsaved_changes::DirtyDocument;
use crate::rail::ToolId;
use crate::session::SessionController;
use crate::tabs::import::ImportRequest;
use crate::tabs::party::PartyTab;
use crate::widgets::document_list::ListBanner;
use crate::windows::QuitAnswer;
use crate::windows::quit;

pub(super) enum PendingGuard {
    CloseWindow(ClosePrompt),
    QuitApp(ClosePrompt),
    SwitchGame(Game),
    NewBuild(Game),
    CloseBuild(Game),
    LoadSaved(String),
    ImportFile(PathBuf),
    Import(ImportRequest),
    NewAtlasTree,
    LoadAtlasTree { path: String, switch_game: bool },
    ImportAtlas { input: String, switch_game: bool },
}

impl PendingGuard {
    /// The tools whose unsaved changes this guard protects: every tool when the window or app
    /// closes or switches games, else the tool of the document that the guarded action replaces.
    pub(super) const fn tools(&self) -> &'static [ToolId] {
        match self {
            Self::CloseWindow(_)
            | Self::QuitApp(_)
            | Self::SwitchGame(_)
            | Self::LoadAtlasTree {
                switch_game: true, ..
            }
            | Self::ImportAtlas {
                switch_game: true, ..
            } => &ToolId::ALL,
            Self::NewAtlasTree
            | Self::LoadAtlasTree {
                switch_game: false, ..
            }
            | Self::ImportAtlas {
                switch_game: false, ..
            } => &[ToolId::Atlas],
            Self::NewBuild(_)
            | Self::CloseBuild(_)
            | Self::LoadSaved(_)
            | Self::ImportFile(_)
            | Self::Import(_) => &[ToolId::Builds],
        }
    }
}

impl DesktopApp {
    pub(super) fn guard_window_close(window: &Window, cx: &Context<Self>) {
        let app_weak = cx.entity().downgrade();
        window.on_window_should_close(cx, move |_, cx| {
            app_weak.update(cx, Self::may_close_window).unwrap_or(true)
        });
    }

    /// Closes the window, as its close button does: a window with unsaved work comes to the front
    /// and asks first.
    pub(crate) fn request_close_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.may_close_window(cx) {
            window.remove_window();
        } else {
            window.activate_window();
        }
    }

    /// Whether the window can close now. Otherwise it shows the unsaved-changes prompt.
    fn may_close_window(&mut self, cx: &mut Context<Self>) -> bool {
        self.commit_party_draft(cx);
        if !self
            .close_guard
            .must_prompt_for_dirty(self.has_any_unsaved_work(cx))
        {
            return true;
        }
        if let Some(prompt) = self.close_guard.open_prompt() {
            self.pending_guard = Some(PendingGuard::CloseWindow(prompt));
            cx.notify();
        }
        false
    }

    /// Dirty documents covered by the active pending guard.
    pub(crate) fn pending_guard_dirty_documents(&self, cx: &App) -> Vec<DirtyDocument> {
        let Some(pending) = &self.pending_guard else {
            return Vec::new();
        };
        self.dirty_documents(pending.tools(), cx)
    }

    /// Queues the edit of the focused Party editor, so that the dirty check and a save include it.
    /// Shortcuts and the window close do not move the focus, so the editor does not save on blur.
    pub(crate) fn commit_party_draft(&self, cx: &mut Context<Self>) {
        self.party_tab().update(cx, PartyTab::commit_draft);
    }

    /// Requests a guarded game switch (matching clicking the other game button in the header).
    pub fn request_switch_game(&mut self, game: Game, cx: &mut Context<Self>) {
        if self.session.read(cx).active_game() == game {
            return;
        }
        self.commit_party_draft(cx);
        if self.has_any_unsaved_work(cx) {
            self.pending_guard = Some(PendingGuard::SwitchGame(game));
            cx.notify();
            return;
        }
        self.perform_switch_game(game, cx);
    }

    /// Executes an approved game switch for both the Builds session and the Atlas tool.
    fn perform_switch_game(&mut self, game: Game, cx: &mut Context<Self>) {
        self.session
            .update(cx, |session, cx| session.switch_game(game, cx));
        self.reset_atlas_for_game(game, cx);
    }

    /// Confirms the currently open unsaved-changes dialog with `save = false` (Don't Save).
    pub fn discard_pending_guard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.guard_save_queue.clear();
        let Some(pending) = self.pending_guard.take() else {
            return;
        };
        self.complete_guard(pending, window, cx);
    }

    /// Cancels the currently open unsaved-changes dialog.
    pub fn cancel_pending_guard(&mut self, cx: &mut Context<Self>) {
        self.guard_save_queue.clear();
        if let Some(pending) = self.pending_guard.take() {
            match pending {
                PendingGuard::CloseWindow(prompt) => prompt.close(false),
                PendingGuard::QuitApp(prompt) => {
                    prompt.close(false);
                    cx.defer(quit::stop);
                }
                PendingGuard::SwitchGame(_)
                | PendingGuard::NewBuild(_)
                | PendingGuard::CloseBuild(_)
                | PendingGuard::LoadSaved(_)
                | PendingGuard::ImportFile(_)
                | PendingGuard::Import(_)
                | PendingGuard::NewAtlasTree
                | PendingGuard::LoadAtlasTree { .. }
                | PendingGuard::ImportAtlas { .. } => {}
            }
            cx.notify();
        }
    }

    /// Answers a quit request: the window agrees when it has no unsaved work, and otherwise shows
    /// the unsaved-changes prompt in front.
    pub(crate) fn ask_to_quit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> QuitAnswer {
        if !self
            .close_guard
            .must_prompt_for_dirty(self.has_any_unsaved_work(cx))
        {
            return QuitAnswer::Agrees;
        }
        let Some(prompt) = self.close_guard.open_prompt() else {
            return QuitAnswer::Refuses;
        };
        self.pending_guard = Some(PendingGuard::QuitApp(prompt));
        window.activate_window();
        cx.notify();
        QuitAnswer::Asking
    }

    /// Whether the window shows the unsaved-changes prompt of a quit.
    pub(crate) const fn is_asking_to_quit(&self) -> bool {
        matches!(self.pending_guard, Some(PendingGuard::QuitApp(_)))
    }

    /// Requests starting a fresh clean build for the active game (guarded when dirty).
    pub fn request_new_build(&mut self, cx: &mut Context<Self>) {
        self.commit_party_draft(cx);
        let game = self.session.read(cx).active_game();
        if self.session.read(cx).has_unsaved_work() {
            self.pending_guard = Some(PendingGuard::NewBuild(game));
            cx.notify();
            return;
        }
        self.session
            .update(cx, |session, cx| session.new_build(game, cx));
    }

    /// Requests closing the active build, starting a clean build, and opening the Builds home page.
    pub fn request_close_build(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.commit_party_draft(cx);
        let game = self.session.read(cx).active_game();
        if self.session.read(cx).has_unsaved_work() {
            self.pending_guard = Some(PendingGuard::CloseBuild(game));
            cx.notify();
            return;
        }
        self.session
            .update(cx, |session, cx| session.new_build(game, cx));
        self.open_builds_home(None, window, cx);
    }

    /// Saves every dirty tool covered by the active guard in order, then completes the pending
    /// operation on success. An unnamed document opens `Save` (`SaveAsModal`) to name it first.
    pub fn save_and_complete_guard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.guard_save_queue = self
            .pending_guard_dirty_documents(cx)
            .into_iter()
            .map(|doc| doc.tool)
            .collect();
        self.save_next_guard_tool(window, cx);
    }

    /// Advances the queued guard saves one tool at a time until all succeed or one cancels.
    pub(super) fn save_next_guard_tool(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tool) = self.guard_save_queue.pop_front() {
            match tool {
                ToolId::Builds => self.save_builds_for_guard(window, cx),
                ToolId::Atlas => self.save_atlas_for_guard(window, cx),
            }
            return;
        }
        if let Some(pending) = self.pending_guard.take() {
            self.complete_guard(pending, window, cx);
        }
    }

    fn save_builds_for_guard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_named = self
            .session
            .read(cx)
            .build()
            .is_some_and(|b| b.session.active_build_name.is_some());
        if !is_named {
            self.dialogs.open_save_as_for_guard(
                SaveAsTarget::Build(self.session.clone()),
                |this: &mut Self| &mut this.dialogs,
                Self::guard_save_callbacks(),
                window,
                cx,
            );
            return;
        }
        let window_handle = window.window_handle();
        let app_weak = cx.entity().downgrade();
        self.session.update(cx, |session, cx| {
            session.save_active_build(
                Some(move |saved: bool, cx: &mut Context<SessionController>| {
                    cx.defer(move |cx| {
                        let _ = window_handle.update(cx, |_, window, cx| {
                            let _ = app_weak.update(cx, |this, cx| {
                                if saved {
                                    this.save_next_guard_tool(window, cx);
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
                let id = window.window_handle().window_id();
                let revision = self.quit_revision(cx);
                cx.defer(move |cx| quit::agree(id, revision, prompt, cx));
            }
            PendingGuard::SwitchGame(game) => self.perform_switch_game(game, cx),
            PendingGuard::NewBuild(game) => {
                self.session
                    .update(cx, |session, cx| session.new_build(game, cx));
            }
            PendingGuard::CloseBuild(game) => {
                self.session
                    .update(cx, |session, cx| session.new_build(game, cx));
                self.open_builds_home(None, window, cx);
            }
            PendingGuard::LoadSaved(path) => self.load_guarded_build(path, window, cx),
            PendingGuard::ImportFile(path) => self.import_guarded_file(path, window, cx),
            PendingGuard::Import(request) => {
                self.session.update(cx, |session, cx| {
                    session.import_build(request.code, request.target, request.import_link, cx);
                });
            }
            PendingGuard::NewAtlasTree => self.new_atlas_tree(window, cx),
            PendingGuard::LoadAtlasTree { path, .. } => self.load_atlas_tree(path, window, cx),
            PendingGuard::ImportAtlas { input, .. } => self.import_atlas(&input, window, cx),
        }
        cx.notify();
    }

    /// Loads a saved build after the guard. A build that does not load reopens the Builds home
    /// page with the error, as upstream returns to the build list.
    pub(super) fn load_guarded_build(
        &mut self,
        path: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let window_handle = window.window_handle();
        let app_weak = cx.entity().downgrade();
        self.session.update(cx, |session, cx| {
            session.load_saved_build(
                path,
                false,
                move |result, cx: &mut App| {
                    let Err(message) = result else {
                        return;
                    };
                    let _ = window_handle.update(cx, |_, window, cx| {
                        let _ = app_weak.update(cx, |this, cx| {
                            this.open_builds_home(
                                Some(ListBanner {
                                    is_error: true,
                                    message,
                                }),
                                window,
                                cx,
                            );
                        });
                    });
                },
                cx,
            );
        });
    }

    /// Imports a build file after the guard. The imported build stays shown; the Builds home page
    /// opens again only with the error when the import fails.
    fn import_guarded_file(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let window_handle = window.window_handle();
        let app_weak = cx.entity().downgrade();
        self.session.update(cx, |session, cx| {
            session.import_build_file(
                path,
                false,
                move |result, cx: &mut App| {
                    let Err(message) = result else {
                        return;
                    };
                    let banner = ListBanner {
                        is_error: true,
                        message,
                    };
                    let _ = window_handle.update(cx, |_, window, cx| {
                        let _ = app_weak.update(cx, |this, cx| {
                            this.open_builds_home(Some(banner), window, cx);
                        });
                    });
                },
                cx,
            );
        });
    }
}
