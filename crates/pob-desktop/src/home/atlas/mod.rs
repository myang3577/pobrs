//! Atlas home page: the import panel over the cards of the saved atlas trees, with their folders,
//! search, drag-and-drop, clipboard moves, inline forms, and `New atlas tree`.

mod import;
pub mod rules;

use std::path::PathBuf;

use gpui::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    ParentElement, Render, Subscription, Task, Window,
};
use pob_core::Game;
use pob_session::AtlasSession;
use pob_session::library::SavedAtlasList;
use rubigo::{
    Button, IconName, Select, SelectEntry, SelectEvent, SelectPlacement, TextInput, TextInputEvent,
};

use crate::actions::ATLAS_HOME_CONTEXT;
use crate::atlas::controller::{AtlasController, AtlasEvent};
use crate::home::builds::rules::GAME_FILTERS;
use crate::home::document_home::{
    CardArt, DocumentCard, DocumentHome, ListChange, ListDone, ListState, home_column, home_root,
    render_list_column, render_toolbar, subscribe_search,
};
use crate::widgets::document_list::rules::{compare_documents, folder_of};
use crate::widgets::document_list::{DocumentListLabels, EntryId, ListBanner};
use rules::{ATLAS_LIST_LABELS, atlas_game_filter_label, card_detail, visible_trees};

/// What the Atlas home page asks of the shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AtlasHomeEvent {
    /// Escape returns to the open atlas tree.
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
    /// The session of the controller. The cards read the point budgets from it when they render,
    /// so a budget shows once the game data loads after the list.
    session: AtlasSession,
    /// The game whose atlas trees the page shows. `None` shows the atlas trees of both games.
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
                    this.state.reset();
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
            state: ListState::new(folder, saved_name, banner, search_input, cx),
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

    fn set_list(&mut self, mut list: SavedAtlasList, _: &mut Context<Self>) {
        list.trees
            .sort_by(|left, right| compare_documents(&left.path, &right.path));
        self.list = list;
    }

    fn visible_documents(&self) -> Vec<usize> {
        visible_trees(
            &self.list,
            &self.state.folder,
            &self.state.search,
            self.game_filter,
        )
    }

    fn card(&self, index: usize, cx: &App) -> DocumentCard {
        let tree = &self.list.trees[index];
        DocumentCard {
            path: tree.path.clone(),
            game: tree.game,
            detail: card_detail(tree, self.session.entry_points(tree).ok()),
            modified: tree.modified,
            is_open: self.controller.read(cx).saved_name() == Some(tree.path.as_str()),
            art: CardArt::Icon(IconName::Compass),
        }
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let toolbar = render_toolbar(
            self,
            ATLAS_LIST_LABELS.root_name,
            [self.game_filter_select.clone()],
            Button::new("atlas-new", "New atlas tree"),
            cx,
        );
        let list_column = render_list_column(self, toolbar, window, cx);
        home_root("atlas-home", ATLAS_HOME_CONTEXT, self, cx).child(
            home_column()
                .child(self.render_import_panel(cx))
                .child(list_column),
        )
    }
}
