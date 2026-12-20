//! Decodes the tree art of the builds that agents open in sessions without a window, so that a
//! window that shows such a tree later draws it at once. The Tree tab of a window decodes the art
//! of its own build.

use gpui::App;
use pob_core::Game;
use pob_session::{BuildSession, SessionChange, SessionId, SessionKind, Sessions};
use rustc_hash::FxHashSet;

use crate::tabs::tree::raster::art_cache::TreeArtCache;
use crate::tabs::tree::tiles::warm::{session_parts, warm};

/// What picks the art of a build: its game, tree version, class, and ascendancy.
type ArtKey = (Game, String, Option<String>, Option<String>);

/// Decodes the tree art of each build of a session without a window when the session opens or
/// its build changes, until the app quits. The art of each [`ArtKey`] decodes once.
pub(super) fn warm_agent_sessions(sessions: &Sessions, cx: &mut App) {
    let changes = sessions.changes();
    let sessions = sessions.clone();
    let art_cache = cx.default_global::<TreeArtCache>().clone();
    let executor = cx.background_executor().clone();
    executor
        .clone()
        .spawn(async move {
            let mut warmed = FxHashSet::default();
            while let Ok(change) = changes.recv().await {
                let (SessionChange::Opened(id) | SessionChange::Build { id, .. }) = change else {
                    continue;
                };
                if id.kind() != SessionKind::Windowless {
                    continue;
                }
                let Some(session) = sessions.get(&id) else {
                    continue;
                };
                let Some(key) = art_key(&sessions, &session, id) else {
                    continue;
                };
                if warmed.contains(&key) {
                    continue;
                }
                if let Ok(Some(parts)) = session_parts(&session, &art_cache) {
                    warm(parts, &executor);
                    warmed.insert(key);
                }
            }
        })
        .detach();
}

/// The art key of the build of `session`. `None` without game data.
fn art_key(sessions: &Sessions, session: &BuildSession, id: SessionId) -> Option<ArtKey> {
    let entry = sessions.list().into_iter().find(|entry| entry.id == id)?;
    let version = session
        .with_game_tree(entry.game, |_, tree| tree.tree_version.clone())
        .ok()??;
    Some((entry.game, version, entry.class_name, entry.ascendancy))
}
