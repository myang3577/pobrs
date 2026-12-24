//! The Builds page: the import panel over the saved builds with their search, sort, game filter,
//! drag-and-drop, clipboard moves, and inline forms, and the user folder.

mod controls;
mod data_status;
pub mod import;
pub mod rules;
#[cfg(test)]
mod rules_tests;
mod user_folder;
mod xml_file;

use std::path::PathBuf;

use gpui::{
    App, Context, Entity, EventEmitter, ExternalPaths, FocusHandle, Focusable, IntoElement, Render,
    Subscription, Task, Window, prelude::*,
};
use pob_build::SavedBuildList;
use pob_core::Game;
use pob_session::settings::{BuildSort, UserFolder};
use rubigo::{Button, Select};

use crate::actions::BUILDS_HOME_CONTEXT;
use crate::home::document_home::{
    DocumentHome, ListChange, ListDone, ListState, home_column, home_root, render_list_column,
    render_toolbar,
};
use crate::session::{ImportRequest, SessionController};
use crate::widgets::document_list::rules::folder_of;
use crate::widgets::document_list::{
    DocumentListLabels, DocumentRow, EntryId, EntryKind, ListBanner,
};
use controls::Controls;
use import::ImportPanel;
use rules::{BUILDS_LIST_LABELS, BuildQuery, BuildRowEntry, entry_kind_to_saved, visible_rows};

/// Events emitted by [`BuildsHome`] to the desktop shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildsHomeEvent {
    /// User pressed Escape, or a build loaded.
    Back,
    /// User clicked `New build` or pressed `Ctrl/Cmd+N` (home closes first).
    NewBuild,
    /// User opened a saved build. The shell asks about unsaved changes first, or loads it with
    /// [`BuildsHome::load_document`].
    Open(String),
    /// User picked a build file to open. The shell asks about unsaved changes first, or imports it
    /// with [`BuildsHome::import_xml_file`].
    OpenXml(PathBuf),
    /// User asked to import a build code, XML, or link.
    Import(ImportRequest),
    /// The import panel added a build to the Compare page.
    Compared,
}

/// The Builds page.
pub struct BuildsHome {
    pub(super) session: Entity<SessionController>,
    pub(super) list: SavedBuildList,
    /// The game whose builds the list shows. `None` shows the builds of both games.
    pub(super) game: Option<Game>,
    pub(super) sort: BuildSort,
    pub(super) state: ListState,
    pub(super) sort_select: Entity<Select>,
    pub(super) game_select: Entity<Select>,
    import: Entity<ImportPanel>,
    focus_handle: FocusHandle,
    /// The user folder whose builds the list shows.
    user_folder: UserFolder,
    pub(super) file_task: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<BuildsHomeEvent> for BuildsHome {}

impl Focusable for BuildsHome {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BuildsHome {
    /// Opens the Builds home page initialized to the active build's folder and selection.
    pub fn new(
        session: Entity<SessionController>,
        initial_banner: Option<ListBanner>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (active_name, game, sort, user_folder) = {
            let s = session.read(cx);
            (
                s.build().and_then(|b| b.session.active_build_name.clone()),
                s.active_game(),
                s.build_session().build_sort(),
                s.build_session().library().user_folder(),
            )
        };
        let initial_folder = active_name.as_deref().map_or_default(folder_of).to_owned();
        let initial_selected = active_name.map(|path| EntryId {
            kind: EntryKind::Document,
            path,
        });

        let controls = Controls::new(&session, game, sort, window, cx);
        let state = ListState::new(
            initial_folder,
            initial_selected,
            initial_banner,
            controls.search_input,
            cx,
        );
        let mut home = Self {
            session,
            list: SavedBuildList::default(),
            game: None,
            sort,
            state,
            sort_select: controls.sort_select,
            game_select: controls.game_select,
            import: controls.import,
            focus_handle: cx.focus_handle(),
            user_folder,
            file_task: None,
            _subscriptions: controls.subscriptions,
        };
        home.reload_list(cx);
        home
    }

    /// The open folder, the search, the game filter, and the sort of the list.
    fn query(&self) -> BuildQuery {
        BuildQuery {
            folder: self.state.folder.clone(),
            search: self.state.search.clone(),
            game: self.game,
            sort: self.sort,
        }
    }

    /// Currently visible rows after filtering and sorting.
    #[must_use]
    pub fn visible_rows(&self) -> Vec<BuildRowEntry> {
        visible_rows(&self.list, &self.query())
    }

    /// The import panel.
    #[must_use]
    pub const fn import_panel(&self) -> &Entity<ImportPanel> {
        &self.import
    }

    /// Changes the sort order and remembers it for the next launch.
    pub fn set_sort(&mut self, sort: BuildSort, cx: &mut Context<Self>) {
        if let Some(ix) = BuildSort::ALL.iter().position(|&s| s == sort) {
            self.sort_select
                .update(cx, |s, cx| s.set_selected(Some(ix), cx));
        }
        self.apply_sort(sort, cx);
    }
}

impl DocumentHome for BuildsHome {
    type List = SavedBuildList;

    const LABELS: DocumentListLabels = BUILDS_LIST_LABELS;

    fn list_state(&self) -> &ListState {
        &self.state
    }

    fn list_state_mut(&mut self) -> &mut ListState {
        &mut self.state
    }

    fn set_list(&mut self, list: SavedBuildList) {
        self.list = list;
    }

    fn document_paths(&self) -> Vec<&str> {
        self.list.builds.iter().map(|b| b.path.as_str()).collect()
    }

    fn folder_paths(&self) -> Vec<&str> {
        self.list.folders.iter().map(|f| f.path.as_str()).collect()
    }

    fn query_list(&self, cx: &App) -> Task<Result<SavedBuildList, String>> {
        let query = self.session.read(cx).query_saved_builds(cx);
        cx.spawn(async move |_| query.await.map_err(|err| err.to_string()))
    }

    fn change_list(
        &mut self,
        change: ListChange,
        done: ListDone<SavedBuildList>,
        cx: &mut Context<Self>,
    ) {
        self.session.update(cx, |session, cx| match change {
            ListChange::CreateFolder(path) => session.create_saved_folder(path, done, cx),
            ListChange::Transfer {
                copy,
                kind,
                from,
                to,
            } => session.transfer_saved(copy, entry_kind_to_saved(kind), from, to, done, cx),
            ListChange::Delete { kind, path } => {
                session.delete_saved(entry_kind_to_saved(kind), path, done, cx);
            }
        });
    }

    fn open_document(&mut self, path: String, cx: &mut Context<Self>) {
        cx.emit(BuildsHomeEvent::Open(path));
    }

    fn new_document(&mut self, cx: &mut Context<Self>) {
        cx.emit(BuildsHomeEvent::NewBuild);
    }

    fn go_back(&mut self, cx: &mut Context<Self>) {
        cx.emit(BuildsHomeEvent::Back);
    }

    fn entry_disk_path(&self, row: &EntryId, cx: &App) -> Result<PathBuf, String> {
        self.session
            .read(cx)
            .build_session()
            .library()
            .saved_entry_path(entry_kind_to_saved(row.kind), &row.path)
            .map_err(|err| err.to_string())
    }
}

impl BuildsHome {
    /// Loads the saved build at `path` while the home stays open: the home closes when the build
    /// loads, and shows the error when it does not.
    pub(crate) fn load_document(&mut self, path: String, cx: &mut Context<Self>) {
        self.state.busy = true;
        self.state.banner = None;
        let weak = cx.entity().downgrade();
        self.session.update(cx, |session, cx| {
            session.load_saved_build(
                path,
                false,
                move |result, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        this.state.busy = false;
                        match result {
                            Ok(()) => cx.emit(BuildsHomeEvent::Back),
                            Err(err) => {
                                this.state.show_error(err);
                                cx.notify();
                            }
                        }
                    });
                },
                cx,
            );
        });
        cx.notify();
    }
}

impl Render for BuildsHome {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows: Vec<DocumentRow> = self
            .visible_rows()
            .iter()
            .map(BuildRowEntry::to_document_row)
            .collect();
        let toolbar = render_toolbar(
            self,
            BUILDS_LIST_LABELS.root_name,
            [self.game_select.clone(), self.sort_select.clone()],
            Button::new("builds-new", "New build"),
            cx,
        );
        let list_column = render_list_column(self, toolbar, &rows, cx);
        let status = self.session.read(cx).status();
        home_root("builds-home", BUILDS_HOME_CONTEXT, self, cx)
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                this.open_dropped_file(paths, cx);
            }))
            .child(
                home_column()
                    .children(data_status::render_data_status(status, cx))
                    .child(self.import.clone())
                    .child(list_column)
                    .child(self.render_user_folder(cx)),
            )
    }
}
