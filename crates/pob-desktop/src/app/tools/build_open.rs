//! Opening and importing builds in [`DesktopApp`] with the unsaved-changes guard. A build of the
//! other game switches the window game, so it asks once about every tool, as the game select
//! does, and the window then starts a new atlas tree of the new game.

use std::path::PathBuf;

use gpui::{App, Context, Window};
use pob_build::{ImportTarget, build_input_game};
use pob_core::Game;

use super::super::DesktopApp;
use super::super::guard::PendingGuard;
use crate::atlas::controller::AtlasController;
use crate::tabs::import::ImportRequest;
use crate::widgets::document_list::ListBanner;

impl DesktopApp {
    /// Whether replacing the build with a build of `target` switches the window game.
    fn switches_game(&self, target: Option<Game>, cx: &App) -> bool {
        target.is_some_and(|game| game != self.session.read(cx).active_game())
    }

    /// Whether replacing the build needs the unsaved-changes prompt: for unsaved changes of any
    /// tool when the build switches the window game, else for unsaved changes of the build.
    fn needs_build_guard(&self, switch_game: bool, cx: &mut Context<Self>) -> bool {
        self.commit_party_draft(cx);
        if switch_game {
            self.has_any_unsaved_work(cx)
        } else {
            self.session.read(cx).has_unsaved_work()
        }
    }

    /// Drops the open atlas tree after the unsaved-changes prompt allowed a build of the other
    /// game. When the build replaces the active one, the window starts a new atlas tree of its
    /// game.
    pub(in crate::app) fn drop_atlas_for_game_switch(&self, cx: &mut App) {
        self.atlas
            .controller
            .update(cx, AtlasController::clear_document);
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
        let switch_game = self.switches_game(game, cx);
        if self.needs_build_guard(switch_game, cx) {
            self.close_builds_home(cx);
            self.pending_guard = Some(PendingGuard::LoadSaved { path, switch_game });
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
        let switch_game = self.switches_game(game, cx);
        if self.needs_build_guard(switch_game, cx) {
            self.close_builds_home(cx);
            self.pending_guard = Some(PendingGuard::ImportFile { path, switch_game });
            cx.notify();
        } else if let Some((home, _)) = &self.builds_home {
            home.update(cx, |home, cx| home.import_xml_file(path, cx));
        }
    }

    /// Imports a build. An import to a new build asks about unsaved changes (and all tools when
    /// switching games). An import to the active build already confirmed overwriting the build in
    /// the Import tab, so it guards only the Atlas tool when switching games.
    pub fn request_import(&mut self, request: ImportRequest, cx: &mut Context<Self>) {
        let switch_game = self.switches_game(build_input_game(&request.code), cx);
        let needs_guard = match request.target {
            ImportTarget::Active => switch_game && self.atlas.is_dirty(cx),
            ImportTarget::New => self.needs_build_guard(switch_game, cx),
        };
        if needs_guard {
            self.pending_guard = Some(PendingGuard::Import {
                request,
                switch_game,
            });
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
        let on_done = Self::reopen_home_on_error(window, cx);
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
        let on_done = Self::reopen_home_on_error(window, cx);
        self.session.update(cx, |session, cx| {
            session.import_build_file(path, false, on_done, cx);
        });
    }

    /// The end of a guarded open: a build that does not open reopens the Builds home page with
    /// the error, as upstream returns to the build list. An opened build stays shown.
    fn reopen_home_on_error<T>(
        window: &Window,
        cx: &Context<Self>,
    ) -> impl FnOnce(Result<T, String>, &mut App) + 'static {
        let window_handle = window.window_handle();
        let app_weak = cx.entity().downgrade();
        move |result, cx| {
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
        }
    }
}
