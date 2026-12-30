//! The Database page: the gems, items, passives, and other things of the active game. It starts
//! with an overview of the types of entries. A list has the search and the categories at the top,
//! the entries on the left, and the selected entry on the right.

mod card;
mod catalog;
mod details;
mod gem;
mod levels;
mod modifiers;
mod overview;
mod quality;
mod render;
mod sections;
mod skills;
#[cfg(test)]
mod tests;
mod unique;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, KeyBinding, Pixels, Point,
    ScrollHandle, ScrollStrategy, Subscription, Task, Window, actions, prelude::*, px,
};
use pob_core::Game;
use pob_format::localize_number;
use pob_session::database::{
    DatabaseCategory, EntryFilter, EntryId, Matches, VariantChoice, matching,
};
use rubigo::{
    List, ListEvent, Select, SelectEntry, SelectEvent, SelectOption, SelectPlacement, TextInput,
    TextInputEvent,
};

use self::catalog::{CategoryRows, Row};
use self::details::{Details, EntryView};
use crate::session::SessionController;
use crate::tabs::tree::raster::art_cache::TreeArtCache;

/// Key context of the page.
const CONTEXT: &str = "Database";
/// Height of a row of the list.
const ROW_HEIGHT_PX: f32 = 44.;
/// The longest search.
const SEARCH_LIMIT: usize = 200;
actions!(
    database,
    [
        /// Select the entry above the selected one.
        SelectPreviousEntry,
        /// Select the entry below the selected one.
        SelectNextEntry,
    ]
);

/// Binds the keys of the page.
pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", SelectPreviousEntry, Some(CONTEXT)),
        KeyBinding::new("down", SelectNextEntry, Some(CONTEXT)),
    ]);
}

/// Where the user is in the database of a game.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Place {
    /// The category whose list shows. `None` shows the overview.
    category: Option<DatabaseCategory>,
    search: String,
    /// The filter of the list. `None` shows all.
    filter: Option<EntryFilter>,
    /// The key of the selected entry.
    selected: Option<String>,
    /// The search of the overview that found the selected entry, or the one for the enchantment of
    /// the entry that has the link to it.
    found_by: String,
    /// The chosen variant to restore when Back returns to this unique.
    variant: Option<VariantChoice>,
}

impl Place {
    /// The overview without a search.
    const fn overview() -> Self {
        Self {
            category: None,
            search: String::new(),
            filter: None,
            selected: None,
            found_by: String::new(),
            variant: None,
        }
    }
}

/// The entries of a game.
enum Catalog {
    /// The entries load. `None` waits for the game data.
    Loading(Option<Task<()>>),
    Ready(Vec<CategoryRows>),
    Failed(String),
}

/// The database of one game.
struct GameDatabase {
    game: Game,
    place: Place,
    /// The places that Back returns to.
    back: Vec<Place>,
    catalog: Catalog,
}

impl GameDatabase {
    const fn new(game: Game) -> Self {
        Self {
            game,
            place: Place::overview(),
            back: Vec::new(),
            catalog: Catalog::Loading(None),
        }
    }

    fn categories(&self) -> &[CategoryRows] {
        match &self.catalog {
            Catalog::Ready(categories) => categories,
            Catalog::Loading(_) | Catalog::Failed(_) => &[],
        }
    }

    /// The entries of `category`, when the game has it.
    fn rows_of(&self, category: DatabaseCategory) -> Option<&CategoryRows> {
        self.categories()
            .iter()
            .find(|rows| rows.category == category)
    }

    /// The entries of the category whose list shows.
    fn category(&self) -> Option<&CategoryRows> {
        self.rows_of(self.place.category?)
    }
}

/// The Database page of a window.
pub struct DatabasePage {
    session: Entity<SessionController>,
    /// The database of the active game.
    shown: GameDatabase,
    /// The database of the other game.
    other: GameDatabase,
    search: Entity<TextInput>,
    filter_select: Entity<Select>,
    /// The filter of each entry of the drop-down. `None` shows all.
    filter_choices: Vec<Option<EntryFilter>>,
    /// The rows of the list.
    rows: Rc<RefCell<Vec<Arc<Row>>>>,
    list: Entity<List>,
    /// The matches of each category while the user searches.
    matches: Vec<(DatabaseCategory, Matches)>,
    details: Details,
    /// The entries of the active game that the user viewed, the last one first.
    viewed: Vec<EntryId>,
    /// The entry that shows now, until the user viewed it.
    viewing: Option<(EntryId, Task<()>)>,
    /// The width of the overview at the last paint.
    overview_width: Rc<Cell<Pixels>>,
    overview_scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

/// What the page asks of its window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DatabaseEvent {
    /// Show the passive with this node ID on the Atlas page.
    ShowOnAtlas(u32),
}

impl EventEmitter<DatabaseEvent> for DatabasePage {}

impl Focusable for DatabasePage {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.search.focus_handle(cx)
    }
}

impl DatabasePage {
    pub(crate) fn new(
        session: Entity<SessionController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| TextInput::search(window, cx).max_chars(SEARCH_LIMIT));
        let filter_select = cx.new(|cx| {
            Select::new("database-filter", Vec::new(), cx)
                .aria_label("Filter")
                .placement(SelectPlacement::Below)
        });
        let rows: Rc<RefCell<Vec<Arc<Row>>>> = Rc::default();
        let list_rows = Rc::clone(&rows);
        let list = cx.new(|cx| {
            List::new(
                "database-list",
                0,
                move |index, _, window, cx| {
                    let row = list_rows.borrow().get(index).cloned();
                    render::render_row(index, row.as_deref(), window, cx)
                },
                cx,
            )
            .row_height(px(ROW_HEIGHT_PX))
            .aria_label("Entries")
            .empty_text("Nothing matches your search.")
        });
        let subscriptions = vec![
            cx.observe_in(&session, window, |this, _, window, cx| {
                this.follow_session(window, cx);
            }),
            cx.subscribe_in(
                &search,
                window,
                |this, search, event, window, cx| match event {
                    TextInputEvent::Change => {
                        let text = search.read(cx).text().to_string();
                        this.search_for(text, window, cx);
                    }
                    TextInputEvent::Submit => this.open_best_result(window, cx),
                    TextInputEvent::Cancel => {}
                },
            ),
            cx.subscribe_in(&filter_select, window, |this, _, event, window, cx| {
                if let SelectEvent::Change(index) = *event {
                    this.choose_filter(index, window, cx);
                }
            }),
            cx.subscribe_in(&list, window, |this, _, event, window, cx| {
                if let ListEvent::Select(Some(index)) = *event {
                    this.select_row(index, window, cx);
                }
            }),
        ];
        let game = session.read(cx).active_game();
        let other = match game {
            Game::Poe1 => Game::Poe2,
            Game::Poe2 => Game::Poe1,
        };
        let mut page = Self {
            session,
            shown: GameDatabase::new(game),
            other: GameDatabase::new(other),
            search,
            filter_select,
            filter_choices: Vec::new(),
            rows,
            list,
            matches: Vec::new(),
            details: Details::default(),
            viewed: Vec::new(),
            viewing: None,
            overview_width: Rc::default(),
            overview_scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        };
        page.load(window, cx);
        page
    }

    /// Shows the database of the active game, and loads its entries after the game data loaded.
    fn follow_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.session.read(cx).active_game() != self.shown.game {
            // The view belongs to the other game.
            self.viewing = None;
            std::mem::swap(&mut self.shown, &mut self.other);
            self.details = Details::default();
            self.show_place(window, cx);
        }
        self.load(window, cx);
    }

    /// Loads the entries of the game that shows, unless they loaded or load now.
    fn load(&mut self, window: &Window, cx: &mut Context<Self>) {
        let game = self.shown.game;
        if !matches!(self.shown.catalog, Catalog::Loading(None))
            || !self.session.read(cx).is_data_loaded(game)
        {
            return;
        }
        let art_cache = cx.default_global::<TreeArtCache>().clone();
        let request = self
            .session
            .read(cx)
            .query(move |session| catalog::load(session, game, &art_cache), cx);
        let task = cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let catalog = match result {
                    Ok(Some(categories)) => Catalog::Ready(categories),
                    Ok(None) => Catalog::Loading(None),
                    Err(error) => Catalog::Failed(error.to_string()),
                };
                if this.shown.game == game {
                    this.shown.catalog = catalog;
                    this.show_place(window, cx);
                    // The user can search before the entries loaded.
                    this.show_match(window, cx);
                } else {
                    this.other.catalog = catalog;
                }
            });
        });
        self.shown.catalog = Catalog::Loading(Some(task));
        cx.notify();
    }

    /// Searches for `text` and selects the first match. When the category has no match, the first
    /// one with a match shows.
    fn search_for(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.shown.place.search == text {
            return;
        }
        // The end of a search keeps the entry that it found.
        if !text.trim().is_empty() {
            self.shown.place.selected = None;
        }
        self.shown.place.search = text;
        if self.shown.place.category.is_none() {
            self.overview_scroll.set_offset(Point::default());
        }
        self.refilter(window, cx);
        self.show_match(window, cx);
        if self.is_searching() {
            self.view_selected(cx);
        }
    }

    fn is_searching(&self) -> bool {
        !self.shown.place.search.trim().is_empty()
    }

    /// Shows the first category with a match when the list that shows has none.
    fn show_match(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.shown.place.category else {
            return;
        };
        let mut matches = self
            .matches
            .iter()
            .filter(|(_, matches)| !matches.rows.is_empty());
        if matches.clone().any(|(category, _)| *category == open) {
            return;
        }
        if let Some(&(category, _)) = matches.next() {
            self.choose_category(category, window, cx);
        }
    }

    /// The text of the search.
    #[cfg(test)]
    pub(crate) fn search_text(&self, cx: &App) -> String {
        self.search.read(cx).text().to_string()
    }

    /// Shows `category` with the current search.
    fn choose_category(
        &mut self,
        category: DatabaseCategory,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.shown.place.category == Some(category) {
            return;
        }
        let search = std::mem::take(&mut self.shown.place.search);
        self.go_to(
            Place {
                category: Some(category),
                search,
                ..Place::overview()
            },
            window,
            cx,
        );
    }

    /// Shows the entries of `category` that pass `filter`.
    fn open_list(
        &mut self,
        category: DatabaseCategory,
        filter: Option<EntryFilter>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let place = Place {
            category: Some(category),
            filter,
            ..Place::overview()
        };
        self.go_to(place, window, cx);
    }

    /// Shows the overview without a search.
    pub(crate) fn show_overview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.overview_scroll.set_offset(Point::default());
        self.go_to(Place::overview(), window, cx);
    }

    /// Shows `place`. Back does not return from it.
    fn go_to(&mut self, place: Place, window: &mut Window, cx: &mut Context<Self>) {
        self.shown.back.clear();
        self.shown.place = place;
        self.show_place(window, cx);
        self.focus_search(window, cx);
    }

    /// Gives the focus to the search. The button that the user clicked can go away with its place,
    /// and the keys of the page must work after the click.
    fn focus_search(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus_handle(cx), cx);
    }

    /// Shows only the entries that pass the choice `index` of the drop-down.
    fn choose_filter(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.shown.place.filter = self.filter_choices.get(index).cloned().flatten();
        self.refilter(window, cx);
    }

    /// Puts the place of the game in the controls.
    fn show_place(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.shown.place.category.is_none() {
            // The overview shows the last entry at once.
            if let Some((id, _)) = self.viewing.take() {
                self.record_view(id, cx);
            }
            self.load_viewed(cx);
        }
        let place = &self.shown.place;
        let filters = self
            .shown
            .category()
            .map_or(&[][..], |rows| rows.filters.as_slice());
        let mut entries = vec![SelectEntry::Option(SelectOption::new("All"))];
        let mut choices = vec![None];
        for choice in filters {
            let heading = choice.filter.heading();
            let last = choices.last().and_then(Option::as_ref);
            if last.map(EntryFilter::heading) != Some(heading) {
                entries.push(SelectEntry::Heading(heading.into()));
                choices.push(None);
            }
            let label = choice.filter.label().into_owned();
            entries.push(SelectEntry::Option(SelectOption::new(label)));
            choices.push(Some(choice.filter.clone()));
        }
        let selected = choices
            .iter()
            .position(|choice| place.filter.is_some() && *choice == place.filter)
            .unwrap_or_default();
        self.filter_choices = choices;
        self.filter_select.update(cx, |select, cx| {
            select.set_entries(entries, cx);
            select.set_selected(Some(selected), cx);
        });
        let search = place.search.clone();
        let placeholder = if place.category.is_none() {
            let categories = self.shown.categories().iter();
            let count: usize = categories.map(|rows| rows.rows.len()).sum();
            format!(
                "Search {} gems, items, passives, and more",
                localize_number(&count.to_string())
            )
        } else {
            "Search".to_owned()
        };
        self.search.update(cx, |input, cx| {
            input.set_placeholder(placeholder, cx);
            if input.text().as_ref() != search {
                input.set_text(search, cx);
            }
        });
        self.refilter(window, cx);
    }

    /// Shows the entries that match the search. The selected entry stays selected while the list
    /// has it, else the first entry is selected.
    fn refilter(&mut self, window: &Window, cx: &mut Context<Self>) {
        let place = &self.shown.place;
        self.matches = if place.search.trim().is_empty() {
            Vec::new()
        } else {
            let categories = self.shown.categories().iter();
            categories
                .map(|rows| {
                    let matches = matching(rows.entries(), &place.search, None);
                    (rows.category, matches)
                })
                .collect()
        };
        let shown: Vec<Arc<Row>> = self.shown.category().map_or_else(Vec::new, |rows| {
            matching(rows.entries(), &place.search, place.filter.as_ref())
                .rows
                .into_iter()
                .filter_map(|index| rows.rows.get(index).cloned())
                .collect()
        });
        let selected = place
            .selected
            .as_ref()
            .and_then(|key| shown.iter().position(|row| row.entry.key == *key))
            .or_else(|| (!shown.is_empty()).then_some(0));
        // A place that the user opened before the entries loaded keeps its entry.
        if matches!(self.shown.catalog, Catalog::Ready(_)) {
            self.shown.place.selected = selected
                .and_then(|index| shown.get(index))
                .map(|row| row.entry.key.clone());
        }
        self.check_viewing();
        let count = shown.len();
        *self.rows.borrow_mut() = shown;
        self.list.update(cx, |list, cx| {
            list.reset(count, cx);
            list.set_selected(selected, cx);
            if let Some(index) = selected {
                list.scroll_to_item(index, ScrollStrategy::Center);
            }
        });
        self.load_details(window, cx);
        cx.notify();
    }

    /// Selects the row `index`, as a click or a key does.
    fn select_row(&mut self, index: usize, window: &Window, cx: &mut Context<Self>) {
        let key = self
            .rows
            .borrow()
            .get(index)
            .map(|row| row.entry.key.clone());
        if key.is_some() && key != self.shown.place.selected {
            self.shown.place.selected = key;
            self.shown.back.clear();
            self.load_details(window, cx);
            self.view_selected(cx);
            cx.notify();
        }
    }

    /// Moves the selection one row. The list sends the new selection.
    fn step(&self, delta: isize, cx: &mut Context<Self>) {
        self.list.update(cx, |list, cx| list.select_by(delta, cx));
    }

    /// Opens the entry `id` from a link or from the quick switcher. Back returns to the place that
    /// shows now.
    pub(crate) fn open_entry(&mut self, id: EntryId, window: &mut Window, cx: &mut Context<Self>) {
        let mut from = self.shown.place.clone();
        from.variant = self.entry().and_then(EntryView::chosen_variant);
        let found_by = if from.category.is_none() {
            from.search.clone()
        } else if let Some(search) = self.enchantment_search() {
            // Back returns to the enchantment too.
            from.found_by.clone_from(&search);
            search
        } else {
            String::new()
        };
        self.shown.place = Place {
            category: Some(id.category),
            selected: Some(id.key),
            found_by,
            ..Place::overview()
        };
        self.shown.back.push(from);
        self.show_place(window, cx);
        self.view_selected(cx);
        self.focus_search(window, cx);
    }

    /// Returns to the place before the last link.
    fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(place) = self.shown.back.pop() {
            self.shown.place = place;
            self.show_place(window, cx);
            self.focus_search(window, cx);
        }
    }

    /// The selected entry.
    pub(crate) fn selected_id(&self) -> Option<EntryId> {
        Some(EntryId {
            category: self.shown.place.category?,
            key: self.shown.place.selected.clone()?,
        })
    }

    /// The row of the entry `id`.
    fn row(&self, id: &EntryId) -> Option<Arc<Row>> {
        let rows = self.shown.rows_of(id.category)?;
        rows.row(&id.key).cloned()
    }
}
