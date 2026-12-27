//! Decodes the tree art of the builds that agents open in sessions without a window, so that a
//! window that shows such a tree later draws it at once. The art stays while the session is open
//! and its build uses that tree version. The Tree tab of a window decodes the art of its own build.

#[cfg(test)]
mod tests;

use std::sync::Arc;

use gpui::App;
use pob_core::Game;
use pob_session::{BuildSession, SessionChange, SessionId, SessionKind, Sessions};
use rustc_hash::FxHashMap;

use crate::tabs::tree::raster::art_cache::{TreeArtCache, VersionArt};
use crate::tabs::tree::tiles::warm::{session_parts, warm};

/// What picks the art of a build: its game, tree version, class, and ascendancy.
type ArtKey = (Game, String, Option<String>, Option<String>);

/// Decodes the tree art of each build of a session without a window when the session opens or
/// its build changes, and keeps it until the session closes or its build no longer uses it.
/// Sessions with the same [`ArtKey`] warm the art once.
pub(super) fn warm_agent_sessions(sessions: &Sessions, cx: &mut App) {
    let changes = sessions.changes();
    let sessions = sessions.clone();
    let art_cache = cx.default_global::<TreeArtCache>().clone();
    let executor = cx.background_executor().clone();
    executor
        .clone()
        .spawn(async move {
            let mut held: FxHashMap<SessionId, (ArtKey, VersionArt)> = FxHashMap::default();
            while let Ok(change) = changes.recv().await {
                let id = match change {
                    SessionChange::Opened(id) | SessionChange::Build { id, .. } => id,
                    SessionChange::Closed(id) => {
                        held.remove(&id);
                        continue;
                    }
                };
                if id.kind() != SessionKind::Windowless {
                    continue;
                }
                let Some(session) = sessions.get(&id) else {
                    held.remove(&id);
                    continue;
                };
                let Some(key) = art_key(&sessions, &session, id) else {
                    held.remove(&id);
                    continue;
                };
                if held.get(&id).is_some_and(|(held_key, _)| *held_key == key) {
                    continue;
                }
                let Ok(Some(parts)) = session_parts(&session, &art_cache) else {
                    held.remove(&id);
                    continue;
                };
                let warmed = held.values().any(|(held_key, _)| *held_key == key);
                let art = VersionArt {
                    art: parts.art.clone(),
                    pixmaps: Arc::clone(&parts.pixmaps),
                };
                held.insert(id, (key, art));
                if !warmed {
                    warm(parts, &executor);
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
