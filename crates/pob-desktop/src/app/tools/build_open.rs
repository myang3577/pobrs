//! Opening and importing builds in [`DesktopApp`] with the unsaved-changes guard. A build becomes
//! the open build of its game, and the window switches to that game, so only the open build of that
//! game needs the guard.

use std::path::PathBuf;

use gpui::{App, Context, Window};
use pob_build::{ImportTarget, build_input_game};
use pob_core::Game;

use super::super::DesktopApp;
use super::super::guard::PendingGuard;
use crate::rail::ToolId;
use crate::session::ImportRequest;
use crate::widgets::document_list::ListBanner;

impl DesktopApp {
    /// The game whose open build an open of a build of `target` replaces. An open of an unknown
    /// game fails, which the active game then shows.
    fn game_to_open(&self, target: Option<Game>, cx: &App) -> Game {
        target.unwrap_or_else(|| self.session.read(cx).active_game())
    }

    /// Whether replacing the open build of `game` needs the unsaved-changes prompt.
    fn needs_build_guard(&self, game: Game, cx: &mut Context<Self>) -> bool {
        self.commit_party_draft(cx);
        self.dirty_document(ToolId::Builds, game, cx).is_some()
    }

    /// Opens the saved build at `path`, after the unsaved-changes prompt when it is needed. The
    /// open Builds home page loads the build itself, so that it can show an error.
    pub(crate) fn request_load_saved(
        &mut self,
        path: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let game = self
            .session
            .read(cx)
            .build_session()
            .library()
            .saved_build_game(&path);
        let game = self.game_to_open(game, cx);
        if self.needs_build_guard(game, cx) {
            self.close_builds_home(cx);
            self.pending_guard = Some(PendingGuard::LoadSaved { path, game });
            cx.notify();
        } else if let Some((home, _)) = &self.builds_home {
            home.update(cx, |home, cx| home.load_document(path, cx));
        } else {
            self.load_guarded_build(path, window, cx);
        }
    }

    /// Imports the build file at `path` from the Builds home page, after the unsaved-changes
    /// prompt when it is needed.
    pub(crate) fn request_import_file(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        // A file that cannot be read fails in the import, which shows the error.
        let game = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| build_input_game(&text));
        let game = self.game_to_open(game, cx);
        if self.needs_build_guard(game, cx) {
            self.close_builds_home(cx);
            self.pending_guard = Some(PendingGuard::ImportFile { path, game });
            cx.notify();
        } else if let Some((home, _)) = &self.builds_home {
            home.update(cx, |home, cx| home.import_xml_file(path, cx));
        }
    }

    /// Imports a build, after the unsaved-changes prompt when it is needed. The import panel
    /// already confirmed that an import to the active build overwrites it. A build of the other
    /// game leaves the active build alone, so it needs the prompt for the build that it replaces.
    pub fn request_import(&mut self, request: ImportRequest, cx: &mut Context<Self>) {
        let game = self.game_to_open(build_input_game(&request.code), cx);
        let is_confirmed =
            request.target == ImportTarget::Active && game == self.session.read(cx).active_game();
        if !is_confirmed && self.needs_build_guard(game, cx) {
            self.pending_guard = Some(PendingGuard::Import { request, game });
            cx.notify();
            return;
        }
        self.import_guarded(request, cx);
    }

    /// Imports a build after the guard.
    pub(in crate::app) fn import_guarded(
        &mut self,
        request: ImportRequest,
        cx: &mut Context<Self>,
    ) {
        self.session.update(cx, |session, cx| {
            session.import_build(request.code, request.target, request.import_link, cx);
        });
    }

    /// Loads a saved build after the guard.
    pub(in crate::app) fn load_guarded_build(
        &mut self,
        path: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let on_done = Self::show_guarded_open(window, cx);
        self.session.update(cx, |session, cx| {
            session.load_saved_build(path, false, on_done, cx);
        });
    }

    /// Imports a build file after the guard.
    pub(in crate::app) fn import_guarded_file(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let on_done = Self::show_guarded_open(window, cx);
        self.session.update(cx, |session, cx| {
            session.import_build_file(path, false, on_done, cx);
        });
    }

    /// The end of a guarded open: a build that does not open reopens the Builds home page with
    /// the error, as upstream returns to the build list. An opened build shows.
    fn show_guarded_open<T>(
        window: &Window,
        cx: &Context<Self>,
    ) -> impl FnOnce(Result<T, String>, &mut App) + 'static {
        let window_handle = window.window_handle();
        let app_weak = cx.entity().downgrade();
        move |result, cx| {
            let _ = window_handle.update(cx, |_, window, cx| {
                let _ = app_weak.update(cx, |this, cx| match result {
                    Ok(_) => this.show_build(window, cx),
                    Err(message) => {
                        let banner = ListBanner {
                            is_error: true,
                            message,
                        };
                        this.open_builds_home(Some(banner), window, cx);
                    }
                });
            });
        }
    }
}
