//! The Database page: the gems, items, passives, and other things of the active game. The search
//! and the categories are at the top, the entries on the left, and the selected entry on the right.

mod card;
mod catalog;
mod details;
mod gem;
mod render;
mod sections;
#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, Context, Entity, FocusHandle, Focusable, KeyBinding, ScrollStrategy, Subscription, Task,
    Window, actions, prelude::*, px,
};
use pob_core::Game;
use pob_session::database::{DatabaseCategory, EntryId, matching};
use rubigo::{
    List, ListEvent, Select, SelectEntry, SelectEvent, SelectOption, SelectPlacement, TextInput,
    TextInputEvent,
};

use self::catalog::{CategoryRows, Row};
use self::details::Details;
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
    category: DatabaseCategory,
    search: String,
    /// The kind of entries that the list shows. `None` shows all.
    group: Option<String>,
    /// The key of the selected entry.
    selected: Option<String>,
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
            place: Place {
                category: DatabaseCategory::Gems,
                search: String::new(),
                group: None,
                selected: None,
            },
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

    /// The entries of the category that shows.
    fn category(&self) -> Option<&CategoryRows> {
        self.categories()
            .iter()
            .find(|rows| rows.category == self.place.category)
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
    group_select: Entity<Select>,
    /// The rows of the list.
    rows: Rc<RefCell<Vec<Arc<Row>>>>,
    list: Entity<List>,
    /// The number of matches of each category while the user searches.
    counts: Vec<(DatabaseCategory, usize)>,
    details: Details,
    _subscriptions: Vec<Subscription>,
}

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
        let group_select = cx.new(|cx| {
            Select::new("database-group", Vec::new(), cx)
                .aria_label("Type")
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
            cx.subscribe_in(&search, window, |this, search, event, window, cx| {
                if matches!(event, TextInputEvent::Change) {
                    let text = search.read(cx).text().to_string();
                    this.search_for(text, window, cx);
                }
            }),
            cx.subscribe_in(&group_select, window, |this, _, event, window, cx| {
                if let SelectEvent::Change(index) = *event {
                    this.choose_group(index, window, cx);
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
            group_select,
            rows,
            list,
            counts: Vec::new(),
            details: Details::default(),
            _subscriptions: subscriptions,
        };
        page.load(window, cx);
        page
    }

    /// Shows the database of the active game, and loads its entries after the game data loaded.
    fn follow_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.session.read(cx).active_game() != self.shown.game {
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
        self.refilter(window, cx);
        self.show_match(window, cx);
    }

    /// Shows the first category with a match when the open one has none.
    fn show_match(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let open = self.shown.place.category;
        let mut matches = self.counts.iter().filter(|(_, count)| *count > 0);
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
        let place = &mut self.shown.place;
        if place.category == category {
            return;
        }
        place.category = category;
        place.group = None;
        place.selected = None;
        self.shown.back.clear();
        self.show_place(window, cx);
    }

    /// Shows only the entries of the kind at `index` of the filter, whose first choice shows all.
    fn choose_group(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.shown.place.group = index.checked_sub(1).and_then(|index| {
            let rows = self.shown.category()?;
            rows.groups.get(index).cloned()
        });
        self.refilter(window, cx);
    }

    /// Puts the place of the game in the controls.
    fn show_place(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let place = &self.shown.place;
        let groups = self
            .shown
            .category()
            .map_or(&[][..], |rows| rows.groups.as_slice());
        let selected = place
            .group
            .as_ref()
            .and_then(|group| groups.iter().position(|known| known == group))
            .map_or(0, |index| index + 1);
        let entries = std::iter::once("All types".to_owned())
            .chain(groups.iter().cloned())
            .map(|group| SelectEntry::Option(SelectOption::new(group)))
            .collect();
        self.group_select.update(cx, |select, cx| {
            select.set_entries(entries, cx);
            select.set_selected(Some(selected), cx);
        });
        let search = place.search.clone();
        self.search.update(cx, |input, cx| {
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
        self.counts = if place.search.trim().is_empty() {
            Vec::new()
        } else {
            self.shown
                .categories()
                .iter()
                .map(|rows| {
                    let count = matching(rows.entries(), &place.search, None).len();
                    (rows.category, count)
                })
                .collect()
        };
        let shown: Vec<Arc<Row>> = self.shown.category().map_or_else(Vec::new, |rows| {
            matching(rows.entries(), &place.search, place.group.as_deref())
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
        self.shown.back.push(self.shown.place.clone());
        self.shown.place = Place {
            category: id.category,
            search: String::new(),
            group: None,
            selected: Some(id.key),
        };
        self.show_place(window, cx);
    }

    /// Returns to the place before the last link.
    fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(place) = self.shown.back.pop() {
            self.shown.place = place;
            self.show_place(window, cx);
        }
    }

    /// The selected entry.
    pub(crate) fn selected_id(&self) -> Option<EntryId> {
        Some(EntryId {
            category: self.shown.place.category,
            key: self.shown.place.selected.clone()?,
        })
    }

    /// The row of the entry `id`.
    fn row(&self, id: &EntryId) -> Option<Arc<Row>> {
        let rows = self
            .shown
            .categories()
            .iter()
            .find(|rows| rows.category == id.category)?;
        rows.row(&id.key).cloned()
    }
}
