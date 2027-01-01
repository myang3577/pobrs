//! The open documents of a session, which more than one window can show.

use gpui::{App, AppContext, Entity};
use pob_core::Game;

use crate::atlas::controller::AtlasController;
use crate::dialogs::unsaved_changes::DirtyDocument;
use crate::header::game_metadata::GAMES;
use crate::rail::ToolId;
use crate::session::SessionController;

/// The open build and the open atlas tree of each game. The windows that show the same documents
/// share each edit, the undo history, and the unsaved changes.
#[derive(Clone)]
pub struct Documents {
    /// The open builds.
    pub session: Entity<SessionController>,
    /// The open atlas trees.
    pub atlas: Entity<AtlasController>,
}

impl Documents {
    /// The documents of `session`.
    pub fn new(session: Entity<SessionController>, cx: &mut App) -> Self {
        let atlas_session = session.read(cx).build_session().atlas_session();
        let atlas = cx.new(|cx| AtlasController::new(atlas_session, cx));
        Self { session, atlas }
    }

    /// The open document of `tool` and `game`, when it has unsaved work. The game does not have to
    /// be active.
    #[must_use]
    pub(crate) fn dirty_document(
        &self,
        tool: ToolId,
        game: Game,
        cx: &App,
    ) -> Option<DirtyDocument> {
        let (has_unsaved_work, name) = match tool {
            ToolId::Builds => self.build_state(game, cx)?,
            ToolId::Atlas => self.atlas_state(game, cx)?,
        };
        has_unsaved_work.then_some(DirtyDocument { game, tool, name })
    }

    /// Whether the open build or atlas tree of `game` has unsaved work.
    #[must_use]
    pub fn has_unsaved_work_in(&self, game: Game, cx: &App) -> bool {
        ToolId::ALL
            .into_iter()
            .any(|tool| self.dirty_document(tool, game, cx).is_some())
    }

    /// Whether any open document of either game has unsaved work.
    #[must_use]
    pub fn has_unsaved_work(&self, cx: &App) -> bool {
        GAMES
            .into_iter()
            .any(|game| self.has_unsaved_work_in(game, cx))
    }

    /// Whether the build of `game` has unsaved work, and its saved name.
    fn build_state(&self, game: Game, cx: &App) -> Option<(bool, Option<String>)> {
        let session = self.session.read(cx);
        if session.active_game() != game {
            let kept = session.kept_build()?;
            return Some((kept.has_unsaved_work, kept.name));
        }
        let name = session
            .build()
            .and_then(|build| build.session.active_build_name.clone());
        Some((session.has_unsaved_work(), name))
    }

    /// Whether the atlas tree of `game` has unsaved work, and its saved name.
    fn atlas_state(&self, game: Game, cx: &App) -> Option<(bool, Option<String>)> {
        let atlas = self.atlas.read(cx);
        if atlas.game() != game {
            let kept = atlas.session().kept_tree()?;
            return Some((kept.is_dirty, kept.name));
        }
        Some((atlas.is_dirty(), atlas.saved_name().map(str::to_owned)))
    }
}

#[cfg(test)]
#[path = "documents_tests.rs"]
mod tests;
