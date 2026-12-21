//! What `Save As` saves: the build of the window or its atlas tree, with the saved documents and
//! folders of that library.

use gpui::{App, Entity, Task};
use pob_build::SavedFolderEntry;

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

/// The document that `Save As` saves.
#[derive(Clone)]
pub enum SaveAsTarget {
    /// The build of the window.
    Build(Entity<SessionController>),
    /// The atlas tree of the window.
    Atlas(Entity<AtlasController>),
}

impl SaveAsTarget {
    /// The display name of the root folder.
    pub(super) const fn root_name(&self) -> &'static str {
        match self {
            Self::Build(_) => BUILDS_FOLDER_NAME,
            Self::Atlas(_) => ATLAS_FOLDER_NAME,
        }
    }

    /// The lowercase noun of the document.
    pub(super) const fn noun(&self) -> &'static str {
        match self {
            Self::Build(_) => "build",
            Self::Atlas(_) => "atlas tree",
        }
    }

    /// The saved path of the document, or `None` while it has no name.
    pub(super) fn saved_name(&self, cx: &App) -> Option<String> {
        match self {
            Self::Build(session) => session
                .read(cx)
                .build()
                .and_then(|build| build.session.active_build_name.clone()),
            Self::Atlas(controller) => controller.read(cx).saved_name().map(str::to_owned),
        }
    }

    /// Lists the saved documents and folders in the background.
    pub(super) fn query(&self, cx: &App) -> Task<Result<SavedPaths, String>> {
        match self {
            Self::Build(session) => {
                let query = session.read(cx).query_saved_builds(cx);
                cx.spawn(async move |_| {
                    let list = query.await.map_err(|err| err.to_string())?;
                    Ok(build_paths(&list))
                })
            }
            Self::Atlas(controller) => {
                let query = controller.read(cx).list_trees(cx);
                cx.spawn(async move |_| Ok(atlas_paths(&query.await?)))
            }
        }
    }

    /// Creates the folder `path` and calls `done` with the new lists.
    pub(super) fn create_folder(&self, path: String, done: PathsDone, cx: &mut App) {
        match self {
            Self::Build(session) => session.update(cx, |session, cx| {
                session.create_saved_folder(
                    path,
                    move |result, cx| done(result.map(|list| build_paths(&list)), cx),
                    cx,
                );
            }),
            Self::Atlas(controller) => controller.update(cx, |controller, cx| {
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
            Self::Build(session) => session.update(cx, |session, cx| {
                session.save_build(path, move |result, cx| done(result.map(drop), cx), cx);
            }),
            Self::Atlas(controller) => controller.update(cx, |controller, cx| {
                controller.save_as(path, move |result, cx| done(result.map(drop), cx), cx);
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
