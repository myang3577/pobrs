//! The item databases below the item pool: the unique items, the rare templates, and the `PoE` 1
//! viscera. `PoE` 1 picks one with the "Import from:" drop-down; `PoE` 2 with buttons, or shows
//! both stacked in a window at least 980 pixels high.

mod hover;
mod menu;
mod picker;
mod ranking;
mod render;

use std::collections::HashMap;
use std::sync::Arc;

use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, Focusable, IntoElement, Subscription, Task,
    Window,
};
use pob_core::Game;
use pob_session::views::items::database::{CatalogItem, CharacterLimits, DatabaseKind};
use pob_session::{BuildSession, SessionError};
use rubigo::TextInput;

use self::picker::Picker;
use super::select::choice::{self, Choice};
use crate::session::{CancelableTask, SessionController, SessionEvent};
use crate::widgets::input::focus_within::FocusTargets;
use crate::widgets::item_card::{ItemCardView, ItemPreview};
use crate::widgets::keywords::{TooltipCard, TooltipLock};

/// Window height from which `PoE` 2 shows both databases (`ItemsTab.lua`).
const STACKED_MIN_HEIGHT: f32 = 980.;

/// What the database browser asks of the Items tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DatabaseEvent {
    /// Show item text as the display item.
    Open(String),
    /// The item text under the pointer changed, for the copy key.
    Hover(Option<String>),
    /// Copy item text, from the menu of a row.
    Copy(String),
}

/// The load state of the list of a database.
#[derive(Debug, Clone)]
enum ListState {
    /// The list is loading.
    Loading,
    /// The list failed to load.
    Failed(String),
    /// The items of the list.
    Ready(Arc<Vec<CatalogItem>>),
}

/// Frozen database hover card and its anchor bounds while Alt locks it in place.
#[derive(Clone)]
pub(super) struct LockedDbCard {
    pub(super) anchor: gpui::Bounds<gpui::Pixels>,
    pub(super) card: ItemCardView,
}

impl TooltipCard for LockedDbCard {
    fn id(&self) -> String {
        self.card.tooltip_id()
    }

    fn card(&self, _: &mut Window, _: &mut App) -> Option<AnyElement> {
        Some(self.card.clone().into_any_element())
    }
}

/// The item databases.
pub struct DatabaseBrowser {
    session: Entity<SessionController>,
    game: Game,
    loaded: bool,
    selected: DatabaseKind,
    kind_choice: Choice<DatabaseKind>,
    lists: HashMap<DatabaseKind, ListState>,
    list_tasks: HashMap<DatabaseKind, Task<()>>,
    pickers: HashMap<DatabaseKind, Picker>,
    rank_tasks: HashMap<DatabaseKind, CancelableTask>,
    /// The databases that the Items tab draws. Empty while the tab is hidden.
    shown_kinds: Vec<DatabaseKind>,
    revision: u64,
    hovered: Option<(DatabaseKind, usize)>,
    /// The drawn rows, by database and item index.
    row_focus: FocusTargets<(DatabaseKind, usize)>,
    preview: ItemPreview,
    lock: TooltipLock<LockedDbCard>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<DatabaseEvent> for DatabaseBrowser {}

impl DatabaseBrowser {
    /// The databases of the active game of `session`.
    pub fn new(
        session: Entity<SessionController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (kind_choice, kind_sub) = Choice::new(
            choice::select("db-import-from", "Import from", cx),
            |browser: &Self| Some(&browser.kind_choice),
            Self::select_kind,
            cx,
        );
        let mut subscriptions = vec![
            kind_sub,
            cx.observe(&session, |this, _, cx| this.sync(cx)),
            cx.subscribe(&session, |this, _, event, cx| {
                if matches!(event, SessionEvent::BuildReplaced) {
                    this.reset_sort(cx);
                }
            }),
        ];
        let mut pickers = HashMap::new();
        for kind in [
            DatabaseKind::Unique,
            DatabaseKind::Rare,
            DatabaseKind::Viscera,
        ] {
            let (picker, subs) = Picker::new(kind, window, cx);
            pickers.insert(kind, picker);
            subscriptions.extend(subs);
        }
        let game = session.read(cx).active_game();
        let mut browser = Self {
            session,
            game,
            loaded: false,
            selected: DatabaseKind::Unique,
            kind_choice,
            lists: HashMap::new(),
            list_tasks: HashMap::new(),
            pickers,
            rank_tasks: HashMap::new(),
            shown_kinds: Vec::new(),
            revision: 0,
            hovered: None,
            row_focus: FocusTargets::default(),
            preview: ItemPreview::default(),
            lock: TooltipLock::default(),
            _subscriptions: subscriptions,
        };
        browser.sync(cx);
        browser
    }

    /// The selected database. `PoE` 2 has no viscera.
    #[must_use]
    pub fn active_kind(&self) -> DatabaseKind {
        if self.game == Game::Poe2 && self.selected == DatabaseKind::Viscera {
            DatabaseKind::Unique
        } else {
            self.selected
        }
    }

    /// The listed items of `kind`, filtered and sorted.
    #[must_use]
    pub fn rows(&self, kind: DatabaseKind) -> Vec<&CatalogItem> {
        let (Some(ListState::Ready(items)), Some(picker)) =
            (self.lists.get(&kind), self.pickers.get(&kind))
        else {
            return Vec::new();
        };
        picker.rows.iter().map(|&row| &items[row]).collect()
    }

    fn stacked(&self, window: &Window) -> bool {
        self.game == Game::Poe2 && window.viewport_size().height >= gpui::px(STACKED_MIN_HEIGHT)
    }

    /// The databases that show.
    fn shown(&self, window: &Window) -> Vec<DatabaseKind> {
        if self.stacked(window) {
            vec![DatabaseKind::Unique, DatabaseKind::Rare]
        } else {
            vec![self.active_kind()]
        }
    }

    fn select_kind(&mut self, kind: DatabaseKind, cx: &mut Context<Self>) {
        self.selected = kind;
        self.kind_choice.set(
            kind_options(self.game),
            Some(&self.active_kind()),
            false,
            cx,
        );
        self.ensure_list(kind, cx);
        cx.notify();
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let game = session.active_game();
        let loaded = session.is_data_loaded(game);
        let revision = session.build_revision();
        if game != self.game || loaded != self.loaded {
            self.game = game;
            self.loaded = loaded;
            self.lists.clear();
            self.list_tasks.clear();
            for picker in self.pickers.values_mut() {
                picker.changes.clear();
                picker.selected = None;
            }
        }
        self.kind_choice
            .set(kind_options(game), Some(&self.active_kind()), false, cx);
        let kinds: Vec<DatabaseKind> = if game == Game::Poe2 {
            vec![DatabaseKind::Unique, DatabaseKind::Rare]
        } else {
            vec![self.active_kind()]
        };
        for kind in kinds {
            self.ensure_list(kind, cx);
        }
        if revision != self.revision {
            self.revision = revision;
            for kind in [
                DatabaseKind::Unique,
                DatabaseKind::Rare,
                DatabaseKind::Viscera,
            ] {
                self.refilter(kind, cx);
            }
        }
        cx.notify();
    }

    /// Loads the list of `kind` when the game data is loaded and the list is not there.
    fn ensure_list(&mut self, kind: DatabaseKind, cx: &mut Context<Self>) {
        if !self.loaded || self.lists.contains_key(&kind) {
            return;
        }
        let game = self.game;
        self.lists.insert(kind, ListState::Loading);
        let query = self
            .session
            .read(cx)
            .query(move |session| list_items(session, kind, game), cx);
        let task = cx.spawn(async move |this, cx| {
            let result = query.await;
            let _ = this.update(cx, |this, cx| {
                if this.game != game {
                    return;
                }
                let state = match result {
                    Ok(items) => ListState::Ready(Arc::new(items)),
                    Err(error) => ListState::Failed(error.to_string()),
                };
                this.lists.insert(kind, state);
                this.refilter(kind, cx);
                cx.notify();
            });
        });
        self.list_tasks.insert(kind, task);
    }

    /// The items of the list of `kind`. Empty until the list is loaded.
    fn items(&self, kind: DatabaseKind) -> Arc<Vec<CatalogItem>> {
        match self.lists.get(&kind) {
            Some(ListState::Ready(items)) => Arc::clone(items),
            _ => Arc::new(Vec::new()),
        }
    }

    /// Filters and sorts the items of `kind` again, and ranks them by the sort stat after a delay.
    fn refilter(&mut self, kind: DatabaseKind, cx: &mut Context<Self>) {
        self.resort(kind, cx);
        self.rank(kind, true, cx);
    }

    /// Filters and sorts the items of `kind` again.
    fn resort(&mut self, kind: DatabaseKind, cx: &mut Context<Self>) {
        let limits = CharacterLimits::of(self.session.read(cx).build());
        let items = self.items(kind);
        let game = self.game;
        if let Some(picker) = self.pickers.get_mut(&kind) {
            picker.refresh(game, &items, &limits, cx);
        }
        cx.notify();
    }

    /// Sorts the uniques by name again, as a new build does.
    fn reset_sort(&mut self, cx: &mut Context<Self>) {
        if let Some(picker) = self.pickers.get_mut(&DatabaseKind::Unique)
            && !picker.sort_stat.is_empty()
        {
            picker.sort_stat.clear();
            self.refilter(DatabaseKind::Unique, cx);
        }
    }

    /// Stops the rankings while the Items tab is hidden.
    pub fn hide(&mut self, cx: &mut Context<Self>) {
        self.lock.clear();
        self.set_shown(Vec::new(), cx);
    }

    /// The stat that sorts the uniques. Empty sorts them by name.
    #[must_use]
    pub fn unique_sort_stat(&self) -> &str {
        self.pickers
            .get(&DatabaseKind::Unique)
            .map_or("", |picker| picker.sort_stat.as_str())
    }

    /// Focuses the search field of the database (Mod+F): `PoE` 1 switches between the uniques
    /// and the rare templates; `PoE` 2 focuses the search of the selected database.
    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let target = if self.game == Game::Poe2 {
            if self.active_kind() == DatabaseKind::Rare {
                DatabaseKind::Rare
            } else {
                DatabaseKind::Unique
            }
        } else {
            let focused = |kind| {
                self.pickers.get(&kind).is_some_and(|picker| {
                    picker
                        .controls
                        .search
                        .read(cx)
                        .focus_handle(cx)
                        .is_focused(window)
                })
            };
            let in_unique = focused(DatabaseKind::Unique);
            let in_rare = focused(DatabaseKind::Rare);
            if in_unique || (!in_rare && self.active_kind() == DatabaseKind::Rare) {
                DatabaseKind::Rare
            } else {
                DatabaseKind::Unique
            }
        };
        if self.game == Game::Poe1 && self.active_kind() != target {
            self.select_kind(target, cx);
        }
        if let Some(picker) = self.pickers.get(&target) {
            let search = picker.controls.search.clone();
            search.update(cx, TextInput::select_all_text);
            let focus = search.read(cx).focus_handle(cx);
            // A switched database draws its search field in the next frame.
            window.defer(cx, move |window, cx| window.focus(&focus, cx));
        }
        cx.notify();
    }
}

fn kind_options(game: Game) -> Vec<(String, DatabaseKind)> {
    DatabaseKind::for_game(game)
        .iter()
        .map(|kind| (kind.label().to_owned(), *kind))
        .collect()
}

fn list_items(
    session: &BuildSession,
    kind: DatabaseKind,
    game: Game,
) -> Result<Vec<CatalogItem>, SessionError> {
    Ok(match kind {
        DatabaseKind::Unique => session
            .list_uniques(game)?
            .into_iter()
            .map(CatalogItem::from)
            .collect(),
        DatabaseKind::Rare => session
            .list_rares(game)?
            .into_iter()
            .map(CatalogItem::from)
            .collect(),
        DatabaseKind::Viscera => session
            .list_viscera(game)?
            .into_iter()
            .map(CatalogItem::from)
            .collect(),
    })
}
