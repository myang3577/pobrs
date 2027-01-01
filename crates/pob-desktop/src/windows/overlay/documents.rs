//! The documents that the overlay shows over the game: those of the window that the user used last.
//! While no window is open, the overlay opens its own documents. The next window takes them, so
//! that unsaved work always has a window that asks about it.

use gpui::{App, Entity, Global, WindowHandle};
use pob_core::Game;
use pob_session::SessionId;

use super::ActiveOverlay;
use super::app_window::view::AppView;
use crate::app::Documents;
use crate::rail::Page;
use crate::session::{SessionController, StartupBuild};
use crate::windows::{WindowSessions, is_quitting, last_used_window, open_documents};

/// The documents that only the overlay shows.
struct OwnDocuments {
    id: SessionId,
    documents: Documents,
}

impl Global for OwnDocuments {}

/// The documents for the overlay, and the page of their window.
pub(super) struct ShownDocuments {
    pub(super) id: SessionId,
    pub(super) documents: Documents,
    pub(super) page: Option<Page>,
}

/// The documents that the overlay shows now. Without a window, it opens the last saved build, or a
/// new build of `game`. `None` while a window opens, and while the app quits.
pub(super) fn shown(game: Game, cx: &mut App) -> Option<ShownDocuments> {
    if let Some(window) = last_used_window(cx) {
        let app = window.read(cx).ok()?;
        let documents = app.documents();
        return Some(ShownDocuments {
            id: documents.session.read(cx).build_session().id(),
            page: app.active_page(),
            documents,
        });
    }
    if !cx.has_global::<OwnDocuments>() {
        if cx.try_global::<WindowSessions>()?.has_window() || is_quitting(cx) {
            return None;
        }
        let (id, documents) = open_documents(game, StartupBuild::LastBuild, cx);
        cx.set_global(OwnDocuments { id, documents });
    }
    let own = cx.global::<OwnDocuments>();
    Some(ShownDocuments {
        id: own.id,
        documents: own.documents.clone(),
        page: None,
    })
}

/// Takes the documents that only the overlay shows, for a window that opens.
pub(in crate::windows) fn take(cx: &mut App) -> Option<(SessionId, Documents)> {
    cx.has_global::<OwnDocuments>().then(|| {
        let own = cx.remove_global::<OwnDocuments>();
        (own.id, own.documents)
    })
}

/// The build that only the overlay shows, also while its window is hidden.
pub(in crate::windows) fn own_session(cx: &App) -> Option<Entity<SessionController>> {
    let own = cx.try_global::<OwnDocuments>()?;
    Some(own.documents.session.clone())
}

/// Whether the overlay shows documents with unsaved work that no window has.
pub(in crate::windows) fn have_unsaved_work(cx: &App) -> bool {
    cx.try_global::<OwnDocuments>()
        .is_some_and(|own| own.documents.has_unsaved_work(cx))
}

/// Closes the view of the documents of the session `id`, whose window closed.
pub(in crate::windows) fn forget(id: SessionId, cx: &mut App) {
    if let Some(active) = cx.try_global::<ActiveOverlay>() {
        let overlay = active.overlay.clone();
        overlay.update(cx, |overlay, cx| overlay.forget_app(id, cx));
    }
}

/// Whether the user sees the documents of the session `id` over the game.
pub(crate) fn are_over_game(id: SessionId, cx: &App) -> bool {
    cx.try_global::<ActiveOverlay>()
        .is_some_and(|active| active.overlay.read(cx).shows_app_of(id))
}

/// The window with the app that the user sees over the game.
pub(in crate::windows) fn window_over_game(cx: &App) -> Option<WindowHandle<AppView>> {
    let active = cx.try_global::<ActiveOverlay>()?;
    active.overlay.read(cx).shown_window()
}

/// The build that the user sees over the game.
pub(in crate::windows) fn session_over_game(cx: &App) -> Option<&Entity<SessionController>> {
    let active = cx.try_global::<ActiveOverlay>()?;
    active.overlay.read(cx).shown_session()
}
