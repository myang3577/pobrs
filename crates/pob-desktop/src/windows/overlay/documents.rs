//! The documents that the overlay shows over the game: those of the window that the user used last.

use gpui::App;
use pob_session::SessionId;

use super::ActiveOverlay;
use crate::app::Documents;
use crate::rail::Page;
use crate::windows::last_used_window;

/// The documents for the overlay, and the page of their window.
pub(super) struct ShownDocuments {
    pub(super) id: SessionId,
    pub(super) documents: Documents,
    pub(super) page: Option<Page>,
}

/// The documents that the overlay shows now. `None` while no window is open.
pub(super) fn shown(cx: &App) -> Option<ShownDocuments> {
    let app = last_used_window(cx)?.read(cx).ok()?;
    let documents = app.documents();
    Some(ShownDocuments {
        id: documents.session.read(cx).build_session().id(),
        page: app.active_page(),
        documents,
    })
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
