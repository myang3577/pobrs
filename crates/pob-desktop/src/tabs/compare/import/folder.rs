//! The "Import from Folder" list of upstream `OpenImportFolderPopup`: the search and the sort above
//! the shared document list, with its folders and character column, and Open and Close below it.
//! Opening a folder shows its builds; opening a build imports it. The list has no copy, rename,
//! delete, or move of entries, as upstream disables them.

use std::rc::Rc;

use gpui::{
    AppContext, Context, Entity, EventEmitter, IntoElement, ParentElement, Render, Subscription,
    Task, Window, div, prelude::*, px,
};
use pob_build::SavedBuildList;
use pob_core::Game;
use pob_session::settings::BuildSort;
use rubigo::{
    Button, Select, SelectEntry, SelectEvent, SelectPlacement, TextInput, TextInputEvent,
};

use crate::dialogs::form_helpers::ListHandles;
use crate::home::builds::rules::{
    BUILDS_LIST_LABELS, BuildQuery, BuildRowEntry, search_placeholder, visible_rows,
};
use crate::session::SessionController;
use crate::tabs::compare::bars::probe;
use crate::widgets::document_list::list::{
    DocumentListHandlers, ListHeight, render_document_list, render_folder_path,
};
use crate::widgets::document_list::{DocumentRow, EntryId, EntryKind};
use crate::widgets::form;

/// Maximum height of the picker list inside the Compare import popup.
const PICKER_LIST_MAX_HEIGHT_PX: f32 = 360.;

/// What the user did in the list.
pub(super) enum FolderEvent {
    /// Opened the saved build at the path.
    Open(String),
    /// Closed the list.
    Close,
}

/// The saved builds of one game, in folders.
pub(super) struct FolderList {
    game: Game,
    list: SavedBuildList,
    error: Option<String>,
    query: BuildQuery,
    selected: Option<EntryId>,
    search: Entity<TextInput>,
    sort: Entity<Select>,
    list_handles: ListHandles,
    _load: Task<()>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<FolderEvent> for FolderList {}

/// The list without the builds of the other game, which the comparison cannot import.
fn game_list(list: SavedBuildList, game: Game) -> SavedBuildList {
    SavedBuildList {
        builds: list
            .builds
            .into_iter()
            .filter(|build| build.game == Some(game))
            .collect(),
        folders: list.folders,
    }
}

impl FolderList {
    pub(super) fn new(
        game: Game,
        session: &Entity<SessionController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| {
            TextInput::search(window, cx)
                .aria_label("Search")
                .placeholder(search_placeholder(game))
                .compact()
        });
        let entries = BuildSort::ALL
            .into_iter()
            .map(|sort| SelectEntry::option(sort.label()))
            .collect();
        let sort = cx.new(|cx| {
            Select::new("compare-folder-sort", entries, cx)
                .aria_label("Sort builds")
                .placement(SelectPlacement::Below)
                .compact()
                .selected(Some(0))
        });
        let subscriptions = vec![
            cx.subscribe(&search, |list, field, event, cx| {
                if *event == TextInputEvent::Change {
                    list.query.search = field.read(cx).text().to_string();
                    cx.notify();
                }
            }),
            cx.subscribe(&sort, |list, _, event, cx| {
                if let SelectEvent::Change(index) = *event
                    && let Some(&sort) = BuildSort::ALL.get(index)
                {
                    list.query.sort = sort;
                    cx.notify();
                }
            }),
        ];
        let load = session.read(cx).query_saved_builds(cx);
        let load = cx.spawn(async move |list, cx| {
            let result = load.await;
            let _ = list.update(cx, |list, cx| {
                match result {
                    Ok(saved) => list.list = game_list(saved, list.game),
                    Err(err) => list.error = Some(err.to_string()),
                }
                cx.notify();
            });
        });
        Self {
            game,
            list: SavedBuildList::default(),
            error: None,
            query: BuildQuery {
                folder: String::new(),
                search: String::new(),
                game: None,
                sort: BuildSort::Name,
            },
            selected: None,
            search,
            sort,
            list_handles: ListHandles::new(cx),
            _load: load,
            _subscriptions: subscriptions,
        }
    }

    /// Opens a folder, or imports a build.
    fn open(&mut self, row: EntryId, cx: &mut Context<Self>) {
        match row.kind {
            EntryKind::Folder => self.show_folder(row.path, cx),
            EntryKind::Document => cx.emit(FolderEvent::Open(row.path)),
        }
    }

    fn show_folder(&mut self, folder: String, cx: &mut Context<Self>) {
        self.selected = None;
        self.query.folder = folder;
        cx.notify();
    }

    fn handlers(cx: &Context<Self>) -> DocumentListHandlers {
        let select = cx.entity().downgrade();
        let open = cx.entity().downgrade();
        DocumentListHandlers {
            select: Rc::new(move |row, _, cx| {
                let _ = select.update(cx, |list, cx| {
                    list.selected = Some(row);
                    cx.notify();
                });
            }),
            open: Rc::new(move |row, _, cx| {
                let _ = open.update(cx, |list, cx| list.open(row, cx));
            }),
            edits: None,
            menus: None,
        }
    }
}

impl Render for FolderList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows: Vec<DocumentRow> = visible_rows(&self.list, &self.query)
            .iter()
            .map(BuildRowEntry::to_document_row)
            .collect();
        let navigate = cx.entity().downgrade();
        let path = render_folder_path(
            &self.query.folder,
            BUILDS_LIST_LABELS,
            move |folder, _, cx| {
                let _ = navigate.update(cx, |list, cx| list.show_folder(folder, cx));
            },
            None,
            cx,
        );
        let builds = render_document_list(
            &self.query.folder,
            &rows,
            self.selected.as_ref(),
            None,
            BUILDS_LIST_LABELS,
            ListHeight::Max(px(PICKER_LIST_MAX_HEIGHT_PX)),
            &self.list_handles,
            &Self::handlers(cx),
            cx,
        );
        let selected = self.selected.clone();
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(probe("compare-folder-search", self.search.clone()).flex_1())
                    .child(div().min_w(px(160.)).child(self.sort.clone())),
            )
            .when_some(self.error.clone(), ParentElement::child)
            .child(path)
            .child(builds)
            .child(
                form::actions_row()
                    .child(probe(
                        "compare-folder-open",
                        Button::new("compare-folder-open", "Open")
                            .primary()
                            .compact()
                            .disabled(selected.is_none())
                            .on_click(cx.listener(move |list, _, _, cx| {
                                if let Some(row) = selected.clone() {
                                    list.open(row, cx);
                                }
                            })),
                    ))
                    .child(probe(
                        "compare-folder-close",
                        Button::new("compare-folder-close", "Close")
                            .compact()
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(FolderEvent::Close))),
                    )),
            )
    }
}
