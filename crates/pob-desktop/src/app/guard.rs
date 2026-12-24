//! Unsaved-changes confirmation for window close, quit, new or closed build, loading a saved
//! build, imports, and new or opened atlas trees. A close and a quit protect the open documents of
//! both games, and each other action protects the document that it replaces. `tools::build_open`
//! requests the guard of opened and imported builds.

use std::path::PathBuf;

use gpui::{App, Context, Window};
use pob_core::Game;
use pob_session::settings::ClosePrompt;

use super::DesktopApp;
use crate::dialogs::save_as::SaveAsTarget;
use crate::dialogs::unsaved_changes::DirtyDocument;
use crate::header::game_metadata::GAMES;
use crate::rail::ToolId;
use crate::session::ImportRequest;
use crate::tabs::party::PartyTab;
use crate::windows::QuitAnswer;
use crate::windows::quit;

/// The action that waits for the unsaved-changes prompt. `game` is the game of the document that
/// the action opens.
pub(super) enum PendingGuard {
    CloseWindow(ClosePrompt),
    QuitApp(ClosePrompt),
    NewBuild(Game),
    CloseBuild(Game),
    LoadSaved { path: String, game: Game },
    ImportFile { path: PathBuf, game: Game },
    Import { request: ImportRequest, game: Game },
    NewAtlasTree(Game),
    LoadAtlasTree { path: String, game: Game },
    ImportAtlas { input: String, game: Game },
}

impl PendingGuard {
    /// The open document that the action replaces. `None` when the action closes all of them.
    const fn replaced_document(&self) -> Option<(ToolId, Game)> {
        match self {
            Self::CloseWindow(_) | Self::QuitApp(_) => None,
            Self::NewBuild(game)
            | Self::CloseBuild(game)
            | Self::LoadSaved { game, .. }
            | Self::ImportFile { game, .. }
            | Self::Import { game, .. } => Some((ToolId::Builds, *game)),
            Self::NewAtlasTree(game)
            | Self::LoadAtlasTree { game, .. }
            | Self::ImportAtlas { game, .. } => Some((ToolId::Atlas, *game)),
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
        if let Some((tool, game)) = pending.replaced_document() {
            return self.dirty_document(tool, game, cx).into_iter().collect();
        }
        GAMES
            .into_iter()
            .flat_map(|game| ToolId::ALL.map(|tool| (tool, game)))
            .filter_map(|(tool, game)| self.dirty_document(tool, game, cx))
            .collect()
    }

    /// Queues the edit of the focused Party editor, so that the dirty check and a save include it.
    /// Shortcuts and the window close do not move the focus, so the editor does not save on blur.
    pub(crate) fn commit_party_draft(&self, cx: &mut Context<Self>) {
        self.party_tab().update(cx, PartyTab::commit_draft);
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
                PendingGuard::NewBuild(_)
                | PendingGuard::CloseBuild(_)
                | PendingGuard::LoadSaved { .. }
                | PendingGuard::ImportFile { .. }
                | PendingGuard::Import { .. }
                | PendingGuard::NewAtlasTree(_)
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

    /// Saves every dirty document covered by the active guard in order, then completes the pending
    /// operation on success. An unnamed document opens `Save` (`SaveAsModal`) to name it first.
    pub fn save_and_complete_guard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.guard_save_queue = self.pending_guard_dirty_documents(cx).into();
        self.save_next_guard_document(window, cx);
    }

    /// Advances the queued guard saves one document at a time until all succeed or one cancels.
    pub(super) fn save_next_guard_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(document) = self.guard_save_queue.pop_front() {
            self.save_for_guard(&document, window, cx);
        } else if let Some(pending) = self.pending_guard.take() {
            self.complete_guard(pending, window, cx);
        }
    }

    fn save_for_guard(
        &mut self,
        document: &DirtyDocument,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = match document.tool {
            ToolId::Builds => SaveAsTarget::Build(self.session.clone(), document.game),
            ToolId::Atlas => SaveAsTarget::Atlas(self.atlas.controller.clone(), document.game),
            ToolId::Crafting => {
                self.save_next_guard_document(window, cx);
                return;
            }
        };
        if document.name.is_none() {
            self.dialogs.open_save_as_for_guard(
                target,
                |this: &mut Self| &mut this.dialogs,
                Self::guard_save_callbacks(),
                window,
                cx,
            );
            return;
        }
        let window_handle = window.window_handle();
        let app = cx.entity().downgrade();
        let done = move |saved: bool, cx: &mut App| {
            let _ = window_handle.update(cx, |_, window, cx| {
                let _ = app.update(cx, |this, cx| {
                    if saved {
                        this.save_next_guard_document(window, cx);
                    } else {
                        this.cancel_pending_guard(cx);
                    }
                });
            });
        };
        // The save can end at once, while this update of the window still runs.
        target.save_in_place(move |saved, cx| cx.defer(move |cx| done(saved, cx)), cx);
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
            PendingGuard::NewBuild(game) => {
                self.session
                    .update(cx, |session, cx| session.new_build(game, cx));
            }
            PendingGuard::CloseBuild(game) => {
                self.session
                    .update(cx, |session, cx| session.new_build(game, cx));
                self.open_builds_home(None, window, cx);
            }
            PendingGuard::LoadSaved { path, .. } => self.load_guarded_build(path, window, cx),
            PendingGuard::ImportFile { path, .. } => self.import_guarded_file(path, window, cx),
            PendingGuard::Import { request, .. } => self.import_guarded(request, cx),
            PendingGuard::NewAtlasTree(game) => self.new_atlas_tree(game, window, cx),
            PendingGuard::LoadAtlasTree { path, .. } => self.load_atlas_tree(path, window, cx),
            PendingGuard::ImportAtlas { input, .. } => self.import_atlas(&input, window, cx),
        }
        cx.notify();
    }
}
