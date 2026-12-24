//! Atlas home page: the saved atlas trees and their folders, search, drag-and-drop, clipboard
//! moves, inline forms, and `New atlas tree`.

mod import;
pub mod rules;

use std::path::PathBuf;

use gpui::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    ParentElement, Render, Styled, Subscription, Task, Window, div,
};
use jiff::tz::TimeZone;
use pob_core::Game;
use pob_session::AtlasSession;
use pob_session::library::SavedAtlasList;
use rubigo::{
    Button, Select, SelectEntry, SelectEvent, SelectPlacement, TextInput, TextInputEvent,
};

use crate::actions::ATLAS_HOME_CONTEXT;
use crate::atlas::controller::{AtlasController, AtlasEvent};
use crate::atlas::labels::document_label;
use crate::home::builds::rules::GAME_FILTERS;
use crate::home::document_home::{
    DocumentHome, ListChange, ListDone, ListState, back_button, home_column, home_root,
    render_list_column, render_toolbar, subscribe_search,
};
use crate::widgets::document_list::rules::folder_of;
use crate::widgets::document_list::{
    DocumentListLabels, DocumentRow, EntryId, EntryKind, ListBanner,
};
use rules::{ATLAS_LIST_LABELS, atlas_game_filter_label, atlas_rows};

/// What the Atlas home page asks of the shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AtlasHomeEvent {
    /// Back or Escape returns to the open atlas tree.
    Back,
    /// `New atlas tree` or `Ctrl/Cmd+N`.
    NewTree,
    /// Opens the saved atlas tree at this path.
    Open(String),
    /// Imports an atlas tree link or bare code as a new unsaved atlas tree.
    Import(String),
}

/// The full-pane Atlas home page.
pub struct AtlasHome {
    controller: Entity<AtlasController>,
    /// The session of the controller. The rows read the point budgets from it when they render,
    /// so a budget shows once the game data loads after the list.
    session: AtlasSession,
    /// The game whose atlas trees the list shows. `None` shows the atlas trees of both games.
    game_filter: Option<Game>,
    game_filter_select: Entity<Select>,
    list: SavedAtlasList,
    state: ListState,
    pub(super) import_input: Entity<TextInput>,
    pub(super) import_error: Option<String>,
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<AtlasHomeEvent> for AtlasHome {}

impl Focusable for AtlasHome {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl AtlasHome {
    /// Opens the Atlas home page in the folder of the open atlas tree, with `banner`.
    pub fn new(
        controller: Entity<AtlasController>,
        banner: Option<ListBanner>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let saved_name = controller.read(cx).saved_name().map(str::to_owned);
        let folder = saved_name.as_deref().map_or_default(folder_of).to_owned();
        let selected = saved_name.map(|path| EntryId {
            kind: EntryKind::Document,
            path,
        });
        let search_input = cx.new(|cx| {
            TextInput::search(window, cx)
                .placeholder("Search atlas trees")
                .compact()
        });
        let import_input = cx.new(|cx| {
            TextInput::new(window, cx)
                .aria_label("Atlas link or pobrs code")
                .placeholder("pathofexile.com/atlas-skill-tree/\u{2026} or pobrs code")
                .compact()
        });
        let filter_entries = GAME_FILTERS
            .into_iter()
            .map(|game| SelectEntry::option(atlas_game_filter_label(game)))
            .collect();
        let game_filter_select = cx.new(|cx| {
            Select::new("atlas-game-filter-select", filter_entries, cx)
                .aria_label("Filter atlas trees by game")
                .placement(SelectPlacement::Below)
                .compact()
                .selected(Some(0))
        });
        let subscriptions = vec![
            subscribe_search(&search_input, window, cx),
            cx.subscribe(&game_filter_select, |this, _, event: &SelectEvent, cx| {
                if let SelectEvent::Change(ix) = *event
                    && let Some(&game) = GAME_FILTERS.get(ix)
                {
                    this.game_filter = game;
                    cx.notify();
                }
            }),
            cx.subscribe(&import_input, |this, _, event, cx| match event {
                TextInputEvent::Change => {
                    this.import_error = None;
                    cx.notify();
                }
                TextInputEvent::Submit => this.submit_import(cx),
                TextInputEvent::Cancel => {}
            }),
            cx.observe(&controller, |_, _, cx| cx.notify()),
            cx.subscribe(&controller, |this, _, event, cx| match event {
                AtlasEvent::ListChanged => this.reload_list(cx),
                AtlasEvent::LibraryChanged => {
                    let state = &mut this.state;
                    state.folder.clear();
                    state.selected = None;
                    state.pending = None;
                    state.clipboard = None;
                    this.reload_list(cx);
                }
            }),
        ];
        let mut home = Self {
            session: controller.read(cx).session().clone(),
            controller,
            game_filter: None,
            game_filter_select,
            list: SavedAtlasList::default(),
            state: ListState::new(folder, selected, banner, search_input, cx),
            import_input,
            import_error: None,
            focus_handle: cx.focus_handle(),
            _subscriptions: subscriptions,
        };
        home.reload_list(cx);
        home
    }

    /// Shows the atlas trees of `game` only, or of both games with `None`.
    pub fn set_game_filter(&mut self, game: Option<Game>, cx: &mut Context<Self>) {
        self.game_filter = game;
        let index = GAME_FILTERS.iter().position(|entry| *entry == game);
        self.game_filter_select
            .update(cx, |select, cx| select.set_selected(index, cx));
        cx.notify();
    }

    /// The paths of the visible rows.
    #[must_use]
    pub fn visible_paths(&self) -> Vec<String> {
        self.rows().into_iter().map(|row| row.path).collect()
    }

    /// The visible rows, with the point counts and budgets of the loaded game data.
    #[must_use]
    pub fn rows(&self) -> Vec<DocumentRow> {
        atlas_rows(
            &self.list,
            &self.state.folder,
            &self.state.search,
            self.game_filter,
            |entry| self.session.entry_points(entry).ok(),
            &TimeZone::system(),
        )
    }
}

impl DocumentHome for AtlasHome {
    type List = SavedAtlasList;

    const LABELS: DocumentListLabels = ATLAS_LIST_LABELS;

    fn list_state(&self) -> &ListState {
        &self.state
    }

    fn list_state_mut(&mut self) -> &mut ListState {
        &mut self.state
    }

    fn set_list(&mut self, list: SavedAtlasList) {
        self.list = list;
    }

    fn document_paths(&self) -> Vec<&str> {
        self.list
            .trees
            .iter()
            .map(|tree| tree.path.as_str())
            .collect()
    }

    fn folder_paths(&self) -> Vec<&str> {
        self.list
            .folders
            .iter()
            .map(|folder| folder.path.as_str())
            .collect()
    }

    fn query_list(&self, cx: &App) -> Task<Result<SavedAtlasList, String>> {
        self.controller.read(cx).list_trees(cx)
    }

    fn change_list(
        &mut self,
        change: ListChange,
        done: ListDone<SavedAtlasList>,
        cx: &mut Context<Self>,
    ) {
        self.controller.update(cx, |controller, cx| {
            controller.change_list(change, done, cx);
        });
    }

    fn open_document(&mut self, path: String, cx: &mut Context<Self>) {
        cx.emit(AtlasHomeEvent::Open(path));
    }

    fn new_document(&mut self, cx: &mut Context<Self>) {
        cx.emit(AtlasHomeEvent::NewTree);
    }

    fn go_back(&mut self, cx: &mut Context<Self>) {
        cx.emit(AtlasHomeEvent::Back);
    }

    fn entry_disk_path(&self, row: &EntryId, cx: &App) -> Result<PathBuf, String> {
        self.controller.read(cx).entry_disk_path(row)
    }
}

impl Render for AtlasHome {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.rows();
        let toolbar = render_toolbar(
            self,
            ATLAS_LIST_LABELS.root_name,
            [self.game_filter_select.clone()],
            Button::new("atlas-new", "New atlas tree"),
            cx,
        );
        let list_column = render_list_column(self, toolbar, &rows, cx);
        let controller = self.controller.read(cx);
        let back = controller
            .has_document()
            .then(|| format!("Back to {}", document_label(controller.saved_name())));
        home_root("atlas-home", ATLAS_HOME_CONTEXT, self, cx).child(
            home_column()
                .children(back.map(|label| {
                    div()
                        .flex()
                        .child(back_button("atlas-home-back", label, cx))
                }))
                .child(self.render_import_panel(cx))
                .child(list_column),
        )
    }
}
