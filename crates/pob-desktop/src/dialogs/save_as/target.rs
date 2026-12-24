//! What `Save As` saves: the open build or atlas tree of a game, with the saved documents and
//! folders of that library.

use gpui::{App, Context, Entity, Task};
use pob_build::SavedFolderEntry;
use pob_core::Game;

use crate::atlas::controller::AtlasController;
use crate::home::atlas::rules::ATLAS_FOLDER_NAME;
use crate::home::builds::rules::BUILDS_FOLDER_NAME;
use crate::home::document_home::ListChange;
use crate::session::SessionController;

/// The saved document paths and the folders of a library.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SavedPaths {
    /// The paths of the saved documents.
    pub documents: Vec<String>,
    /// The folders.
    pub folders: Vec<SavedFolderEntry>,
}

/// Receives the saved paths after a list change, or the error.
type PathsDone = Box<dyn FnOnce(Result<SavedPaths, String>, &mut App)>;

/// The document that `Save As` saves. It stays the same document when the window switches games.
#[derive(Clone)]
pub enum SaveAsTarget {
    /// The open build of a game.
    Build(Entity<SessionController>, Game),
    /// The open atlas tree of a game.
    Atlas(Entity<AtlasController>, Game),
}

impl SaveAsTarget {
    /// The display name of the root folder.
    pub(super) const fn root_name(&self) -> &'static str {
        match self {
            Self::Build(..) => BUILDS_FOLDER_NAME,
            Self::Atlas(..) => ATLAS_FOLDER_NAME,
        }
    }

    /// The lowercase noun of the document.
    pub(super) const fn noun(&self) -> &'static str {
        match self {
            Self::Build(..) => "build",
            Self::Atlas(..) => "atlas tree",
        }
    }

    /// The game of the document.
    pub(super) const fn game(&self) -> Game {
        match self {
            Self::Build(_, game) | Self::Atlas(_, game) => *game,
        }
    }

    /// The saved path of the document, or `None` while it has no name.
    pub(super) fn saved_name(&self, cx: &App) -> Option<String> {
        match self {
            Self::Build(session, game) => {
                let session = session.read(cx);
                if session.active_game() == *game {
                    session.build()?.session.active_build_name.clone()
                } else {
                    session.kept_build()?.name
                }
            }
            Self::Atlas(controller, game) => {
                let controller = controller.read(cx);
                if controller.game() == *game {
                    controller.saved_name().map(str::to_owned)
                } else {
                    controller.session().kept_tree()?.name
                }
            }
        }
    }

    /// Lists the saved documents and folders in the background.
    pub(super) fn query(&self, cx: &App) -> Task<Result<SavedPaths, String>> {
        match self {
            Self::Build(session, _) => {
                let query = session.read(cx).query_saved_builds(cx);
                cx.spawn(async move |_| {
                    let list = query.await.map_err(|err| err.to_string())?;
                    Ok(build_paths(&list))
                })
            }
            Self::Atlas(controller, _) => {
                let query = controller.read(cx).list_trees(cx);
                cx.spawn(async move |_| Ok(atlas_paths(&query.await?)))
            }
        }
    }

    /// Creates the folder `path` and calls `done` with the new lists.
    pub(super) fn create_folder(&self, path: String, done: PathsDone, cx: &mut App) {
        match self {
            Self::Build(session, _) => session.update(cx, |session, cx| {
                session.create_saved_folder(
                    path,
                    move |result, cx| done(result.map(|list| build_paths(&list)), cx),
                    cx,
                );
            }),
            Self::Atlas(controller, _) => controller.update(cx, |controller, cx| {
                controller.change_list(
                    ListChange::CreateFolder(path),
                    Box::new(move |result, cx| done(result.map(|list| atlas_paths(&list)), cx)),
                    cx,
                );
            }),
        }
    }

    /// Saves the document as `path` and calls `done` after.
    pub(super) fn save(
        &self,
        path: String,
        done: impl FnOnce(Result<(), String>, &mut App) + 'static,
        cx: &mut App,
    ) {
        match self {
            Self::Build(session, game) => session.update(cx, |session, cx| {
                if session.active_game() == *game {
                    session.save_build(path, move |result, cx| done(result.map(drop), cx), cx);
                } else {
                    session.save_kept_build(Some(path), done, cx);
                }
            }),
            Self::Atlas(controller, game) => controller.update(cx, |controller, cx| {
                if controller.game() == *game {
                    controller.save_as(path, move |result, cx| done(result.map(drop), cx), cx);
                } else {
                    controller.save_kept(Some(path), done, cx);
                }
            }),
        }
    }

    /// Saves the document at its own saved path and tells `done` whether it saved.
    pub(crate) fn save_in_place(&self, done: impl FnOnce(bool, &mut App) + 'static, cx: &mut App) {
        match self {
            Self::Build(session, game) => session.update(cx, |session, cx| {
                if session.active_game() == *game {
                    let done = move |saved, cx: &mut Context<SessionController>| {
                        cx.defer(move |cx| done(saved, cx));
                    };
                    session.save_active_build(Some(done), cx);
                } else {
                    session.save_kept_build(None, |result, cx| done(result.is_ok(), cx), cx);
                }
            }),
            Self::Atlas(controller, game) => controller.update(cx, |controller, cx| {
                if controller.game() == *game {
                    controller.save(done, cx);
                } else {
                    controller.save_kept(None, |result, cx| done(result.is_ok(), cx), cx);
                }
            }),
        }
    }
}

fn build_paths(list: &pob_build::SavedBuildList) -> SavedPaths {
    SavedPaths {
        documents: list.builds.iter().map(|build| build.path.clone()).collect(),
        folders: list.folders.clone(),
    }
}

fn atlas_paths(list: &pob_session::library::SavedAtlasList) -> SavedPaths {
    SavedPaths {
        documents: list.trees.iter().map(|tree| tree.path.clone()).collect(),
        folders: list.folders.clone(),
    }
}
