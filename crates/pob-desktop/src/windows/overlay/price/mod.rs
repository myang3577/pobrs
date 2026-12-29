//! The price check of the item under the cursor: a card with the price of the exchange in the game,
//! or with the filters of the item and the cheapest listings of the trade site.

mod build;
mod filters;
mod listings;
mod search;
mod text;
mod uniques;
mod view;

use std::sync::Arc;
use std::time::Duration;

use gpui::{
    App, AppContext, Context, Entity, EventEmitter, ScrollHandle, SharedString, Subscription, Task,
    Window,
};
use pob_build::{CancelToken, ItemComparison};
use pob_core::Game;
use pob_session::Sessions;
use pob_session::import::trade::price_check::{PriceBound, PriceCheck, PriceFilter, PriceItemKind};
use pob_session::import::trade::{ExchangeItem, ExchangePrice};
use pob_session::poe_ninja::prices::{NinjaItem, NinjaPrice, PoeNinjaPrices};
use pob_session::views::items::clipboard::game_item::GameItem;
use pob_trade::{Realm, TradeClient};
use rubigo::{NumberField, NumberFieldEvent, TextInputEvent};

use self::search::{Found, Search, SearchFailure};
use self::uniques::UniqueChoice;
use super::Overlay;
use super::card::CardContent;
use crate::assets::asset_path;
use crate::dialogs::trade::site::TradeSite;
use crate::session::CancelableTask;

/// The time in which the same search gets the listings that it found before.
const RESULT_AGE: Duration = Duration::from_mins(3);

/// An item with its price check, before the search.
#[derive(Clone)]
pub(super) struct PricedItem {
    sessions: Sessions,
    ninja: Arc<PoeNinjaPrices>,
    item: GameItem,
    check: PriceCheck,
    /// The paths of the icons of the filters.
    fact_icons: Vec<Option<SharedString>>,
    /// The data of pobrs does not have the item.
    is_new: bool,
    /// The unique items that an unidentified item can be, when there is more than one. The search
    /// starts after the user chose one.
    uniques: Vec<UniqueChoice>,
}

/// The user closed the price check.
pub(super) struct PriceClosed;

/// The price of the exchange in the game.
enum Exchange {
    Loading,
    Found(ExchangePrice),
    Failed,
}

/// The price of poe.ninja. The popup shows each state in one line, so that the filters below it do
/// not move.
enum Ninja {
    Loading,
    Found(NinjaPrice),
    Absent,
}

/// What the popup shows below the filters.
enum Listings {
    /// The search runs.
    Searching,
    /// The trade site lets the app search again in this number of seconds.
    Waiting(i64),
    Found(Found),
    Failed(SearchFailure),
}

/// The fields of a filter.
struct FilterFields {
    min: Option<Entity<NumberField>>,
    max: Option<Entity<NumberField>>,
}

/// The price check of one item.
pub(super) struct PricePopup {
    item: PricedItem,
    icon: Option<SharedString>,
    /// The fields of each filter of the price check.
    fields: Vec<FilterFields>,
    /// The league of the search, when it is known.
    league: Option<String>,
    /// `None` for an item that poe.ninja has no price for.
    ninja: Option<Ninja>,
    /// `None` for an item that the exchange does not have.
    exchange: Option<Exchange>,
    /// `None` while the user must choose a unique item.
    listings: Option<Listings>,
    /// Whether the user changed a filter after the last search started.
    changed: bool,
    /// Whether the search waits for the list of the leagues.
    waits_for_league: bool,
    /// What the item changes in the open build.
    build_effect: Option<ItemComparison>,
    /// Whether the user opened **In your build**.
    shows_build: bool,
    scroll: ScrollHandle,
    task: Option<CancelableTask>,
    ninja_task: Option<Task<()>>,
    build_task: Option<CancelableTask>,
    /// The check of the unique item that the user chose. A new choice stops it.
    unique_task: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<PriceClosed> for PricePopup {}

impl PricedItem {
    /// The price check of `item`. `None` while the game data loads. The first icon can load the
    /// list of all art, which takes too long for the UI thread.
    fn new(
        sessions: Sessions,
        ninja: Arc<PoeNinjaPrices>,
        game: Game,
        item: GameItem,
    ) -> Option<Self> {
        let (item, uniques) = uniques::find(&sessions, game, item);
        let check = sessions.price_check(game, &item).ok()?;
        let is_new = sessions.lacks_game_item(game, &item);
        let filters = check.filters.iter();
        let fact_icons = filters.map(|filter| {
            let path = sessions.fact_icon_art(game, filter.icon?)?;
            Some(asset_path(game, &path).into())
        });
        let fact_icons = fact_icons.collect();
        Some(Self {
            sessions,
            ninja,
            item,
            check,
            fact_icons,
            is_new,
            uniques,
        })
    }
}

impl Overlay {
    /// Opens the price check of `item` over `game`.
    pub(super) fn check_price(
        &mut self,
        game: Game,
        item: Option<GameItem>,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = item else {
            self.open_card(CardContent::Notice("No item under the cursor"), cx);
            return;
        };
        let sessions = self.sessions.clone();
        let ninja = Arc::clone(&self.ninja);
        let check = cx.background_spawn(async move {
            PricedItem::new(sessions, ninja, game, item).map(Box::new)
        });
        self.work = Some(cx.spawn(async move |overlay, cx| {
            let priced = check.await;
            let _ = overlay.update(cx, |overlay, cx| {
                overlay.work = None;
                let content = priced.map_or(
                    CardContent::Notice("pobrs is still loading. Try again in a moment."),
                    CardContent::Price,
                );
                overlay.open_card(content, cx);
            });
        }));
    }
}

impl PricePopup {
    /// The price check of `item`, which searches at once.
    pub(super) fn new(item: PricedItem, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let game = item.check.game;
        let icon = item.sessions.game_item_art(game, &item.item);
        let mut subscriptions = vec![cx.observe_global::<TradeSite>(|popup, cx| {
            if popup.waits_for_league {
                popup.search(cx);
            }
        })];
        let mut fields = Vec::new();
        for (index, filter) in item.check.filters.iter().enumerate() {
            let (has_min, has_max) = match filter.bound {
                PriceBound::Fixed => (false, false),
                PriceBound::Min if filter.is_fact => (true, false),
                PriceBound::Min | PriceBound::Max | PriceBound::Both => (true, true),
            };
            let mut field = |is_min: bool, cx: &mut Context<Self>| {
                let (field, changes) = Self::field(index, filter, is_min, window, cx);
                subscriptions.extend(changes);
                field
            };
            fields.push(FilterFields {
                min: has_min.then(|| field(true, cx)),
                max: has_max.then(|| field(false, cx)),
            });
        }
        let item_is_searched = item.uniques.is_empty();
        let on_exchange = item_is_searched && item.check.kind == PriceItemKind::Named;
        let on_ninja = NinjaItem::of(game, &item.item).is_some();
        let mut popup = Self {
            icon: icon.map(|path| asset_path(game, &path).into()),
            item,
            fields,
            league: None,
            ninja: on_ninja.then_some(Ninja::Loading),
            exchange: on_exchange.then_some(Exchange::Loading),
            listings: (!on_exchange && item_is_searched).then_some(Listings::Searching),
            changed: false,
            waits_for_league: false,
            build_effect: None,
            shows_build: false,
            scroll: ScrollHandle::new(),
            task: None,
            ninja_task: None,
            build_task: None,
            unique_task: None,
            _subscriptions: subscriptions,
        };
        popup.build_task = Some(popup.follow_build(cx));
        if item_is_searched {
            TradeSite::refresh_leagues(popup.realm(), cx);
            popup.search(cx);
        }
        popup
    }

    /// The field for the minimum or the maximum of `filter`, which is the filter `index`.
    fn field(
        index: usize,
        filter: &PriceFilter,
        is_min: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Entity<NumberField>, [Subscription; 2]) {
        let (label, placeholder, value) = if is_min {
            ("Minimum", "min", filter.min)
        } else {
            ("Maximum", "max", filter.max)
        };
        let label = format!("{label} {}", filter.text);
        let field = cx.new(|cx| {
            NumberField::new(value, window, cx)
                .clearable()
                .compact(cx)
                .aria_label(label, cx)
        });
        let other = if is_min { filter.max } else { filter.min };
        field.update(cx, |field, _| field.set_first_step(other));
        let input = field.read(cx).input().clone();
        input.update(cx, |input, cx| input.set_placeholder(placeholder, cx));
        let typed = cx.subscribe(&input, move |popup, input, event, cx| {
            if matches!(event, TextInputEvent::Change) {
                let mut filter = popup.item.check.filters[index].clone();
                let value = if is_min {
                    &mut filter.min
                } else {
                    &mut filter.max
                };
                *value = None;
                let has_text = !input.read(cx).text().trim().is_empty();
                popup.set_filter(index, has_text || filter.has_effect(), cx);
            }
        });
        // The arrow keys change the value without a change of the text by the user.
        let committed = cx.subscribe(&field, move |popup, _, event, cx| {
            let NumberFieldEvent::Commit(value) = *event;
            popup.store_value(index, is_min, value, cx);
        });
        (field, [typed, committed])
    }

    /// Stores the new minimum or maximum of the filter `index`.
    fn store_value(
        &mut self,
        index: usize,
        is_min: bool,
        value: Option<f64>,
        cx: &mut Context<Self>,
    ) {
        let filter = &mut self.item.check.filters[index];
        let fields = &self.fields[index];
        let (stored, other) = if is_min {
            (&mut filter.min, &fields.max)
        } else {
            (&mut filter.max, &fields.min)
        };
        if *stored == value {
            return;
        }
        *stored = value;
        if let Some(other) = other {
            other.update(cx, |other, _| other.set_first_step(value));
        }
        let on = filter.has_effect();
        self.set_filter(index, on, cx);
    }

    const fn realm(&self) -> Realm {
        Realm::of_game(self.item.check.game)[0]
    }

    /// Turns the filter `index` on or off. A new value also turns it on.
    fn set_filter(&mut self, index: usize, on: bool, cx: &mut Context<Self>) {
        self.item.check.filters[index].on = on;
        self.changed = true;
        cx.notify();
    }

    /// Turns the filter `index` on or off with its checkbox. A field that the user edited gives its
    /// value first, because a new value turns its filter on. A filter that needs a value and has
    /// none stays off.
    fn switch_filter(&mut self, index: usize, on: bool, cx: &mut Context<Self>) {
        self.read_fields(cx);
        let on = on && self.item.check.filters[index].has_effect();
        self.set_filter(index, on, cx);
    }

    /// Whether **Search** can start a search.
    const fn can_search(&self) -> bool {
        match self.listings {
            Some(Listings::Found(_)) => self.changed,
            Some(Listings::Failed(_)) => true,
            Some(Listings::Searching | Listings::Waiting(_)) | None => false,
        }
    }

    /// Reads the fields, also one that the user still edits. `false` when a filter that is on
    /// has a field without a number. That field shows it.
    fn read_fields(&mut self, cx: &mut Context<Self>) -> bool {
        let mut valid = true;
        let mut read = |field: &Option<Entity<NumberField>>,
                        on: bool,
                        value: &mut Option<f64>,
                        cx: &mut App| {
            if let Some(field) = field {
                *value = field.update(cx, |field, cx| {
                    field.commit(cx);
                    valid &= !on || !field.input().read(cx).is_invalid();
                    field.value()
                });
            }
        };
        for (fields, filter) in self.fields.iter().zip(&mut self.item.check.filters) {
            read(&fields.min, filter.on, &mut filter.min, cx);
            read(&fields.max, filter.on, &mut filter.max, cx);
            for (field, other) in [(&fields.min, filter.max), (&fields.max, filter.min)] {
                if let Some(field) = field {
                    field.update(cx, |field, _| field.set_first_step(other));
                }
            }
        }
        if valid {
            for filter in &mut self.item.check.filters {
                filter.on &= filter.has_effect();
            }
        }
        valid
    }

    /// The league of the settings, else the current league. `None` while the list of the leagues
    /// loads.
    fn find_league(&self, cx: &mut App) -> Option<Result<String, SearchFailure>> {
        let settings = self.item.sessions.overlay();
        let chosen = settings.league(self.item.check.game).map(str::to_owned);
        let choices = TradeSite::leagues(self.realm(), cx);
        if choices.loading {
            return None;
        }
        if choices.error.is_some() {
            return Some(chosen.ok_or(SearchFailure::NoLeague));
        }
        // A league that ended is not in the list, which has the current league first.
        let chosen = chosen.filter(|league| choices.leagues.contains(league));
        let league = chosen.or_else(|| choices.leagues.into_iter().next());
        Some(league.ok_or(SearchFailure::NoLeague))
    }

    /// Searches again, because the user asks for it.
    fn search_again(&mut self, cx: &mut Context<Self>) {
        TradeSite::retry_leagues(self.realm(), cx);
        self.search(cx);
    }

    /// Gets the price of the exchange, or else searches the trade site with the filters.
    fn search(&mut self, cx: &mut Context<Self>) {
        self.waits_for_league = false;
        cx.notify();
        let league = match self.find_league(cx) {
            None => {
                self.waits_for_league = true;
                self.show_loading();
                return;
            }
            Some(Ok(league)) => league,
            Some(Err(failure)) => {
                self.fail(failure);
                return;
            }
        };
        self.league = Some(league.clone());
        let Some(client) = TradeSite::client(self.item.check.game, cx) else {
            self.fail(SearchFailure::Offline);
            return;
        };
        if self.exchange.is_some() {
            self.ask_exchange(client, league, cx);
        } else {
            self.ask_ninja(league.clone(), cx);
            self.search_trade_site(client, league, cx);
        }
    }

    /// Shows that the price loads, also while only the league list loads.
    fn show_loading(&mut self) {
        if self.exchange.is_some() {
            self.exchange = Some(Exchange::Loading);
        } else {
            self.listings = Some(Listings::Searching);
        }
        if self.ninja.is_some() && self.ninja_task.is_none() {
            self.ninja = Some(Ninja::Loading);
        }
    }

    fn fail(&mut self, failure: SearchFailure) {
        if matches!(self.ninja, Some(Ninja::Loading)) {
            self.ninja = Some(Ninja::Absent);
        }
        if self.exchange.is_some() {
            self.exchange = Some(Exchange::Failed);
        } else {
            self.listings = Some(Listings::Failed(failure));
        }
    }

    /// Gets the price of the exchange. An item without one gets a search of the trade site.
    fn ask_exchange(&mut self, client: TradeClient, league: String, cx: &mut Context<Self>) {
        self.exchange = Some(Exchange::Loading);
        let PricedItem { sessions, item, .. } = self.item.clone();
        let cancel = CancelToken::new();
        let token = cancel.clone();
        let price = cx.background_spawn(async move {
            let item = ExchangeItem {
                name: &item.base_type,
                count: item.facts.stack_size.unwrap_or(1),
            };
            sessions.exchange_price(&client, &league, item, &token)
        });
        let task = cx.spawn(async move |popup, cx| {
            let price = price.await;
            let _ = popup.update(cx, |popup, cx| {
                popup.exchange = match price {
                    Ok(price) => price.map(Exchange::Found),
                    Err(_) => Some(Exchange::Failed),
                };
                if popup.exchange.is_none() {
                    popup.search(cx);
                }
                cx.notify();
            });
        });
        self.task = Some(CancelableTask::new(cancel, task));
    }

    /// Gets the price of poe.ninja one time. An error shows no price: the listings are the main
    /// price.
    fn ask_ninja(&mut self, league: String, cx: &mut Context<Self>) {
        if self.ninja_task.is_some() {
            return;
        }
        if self.ninja.is_none() {
            return;
        }
        self.ninja = Some(Ninja::Loading);
        let game = self.item.check.game;
        let PricedItem { ninja, item, .. } = self.item.clone();
        let price = cx.background_spawn(async move {
            let item = NinjaItem::of(game, &item)?;
            ninja.price(game, &league, &item).ok().flatten()
        });
        self.ninja_task = Some(cx.spawn(async move |popup, cx| {
            let price = price.await;
            let _ = popup.update(cx, |popup, cx| {
                popup.ninja = Some(price.map_or(Ninja::Absent, Ninja::Found));
                cx.notify();
            });
        }));
    }

    fn search_trade_site(&mut self, client: TradeClient, league: String, cx: &mut Context<Self>) {
        if !self.read_fields(cx) {
            // The league list loaded after the edit, so no listings show yet.
            if matches!(self.listings, Some(Listings::Searching)) {
                self.listings = Some(Listings::Failed(SearchFailure::NotANumber));
            }
            cx.notify();
            return;
        }
        self.changed = false;
        self.listings = Some(Listings::Searching);
        let search = Search {
            client,
            realm: self.realm(),
            league,
            body: self.item.check.body(),
            has_filters: self.item.check.filters.iter().any(|filter| filter.on),
        };
        if let Some(found) = search.recent(cx) {
            self.listings = Some(Listings::Found(found));
            return;
        }
        let cancel = CancelToken::new();
        let (waits, waited) = async_channel::unbounded();
        let result = search.start(waits, cancel.clone(), cx);
        let task = cx.spawn(async move |popup, cx| {
            // The channel closes at the end of the search.
            while let Ok(seconds) = waited.recv().await {
                let _ = popup.update(cx, |popup, cx| {
                    popup.listings = Some(match seconds {
                        0 => Listings::Searching,
                        seconds => Listings::Waiting(seconds),
                    });
                    cx.notify();
                });
            }
            let result = result.await;
            let _ = popup.update(cx, |popup, cx| {
                popup.listings = Some(match result {
                    Ok(found) => {
                        search.keep(&found, cx);
                        Listings::Found(found)
                    }
                    Err(failure) => Listings::Failed(failure),
                });
                cx.notify();
            });
        });
        self.task = Some(CancelableTask::new(cancel, task));
    }

    /// Opens the search with the present filters on the trade site.
    fn open_trade_site(&mut self, cx: &mut Context<Self>) {
        if self.read_fields(cx)
            && let Some(league) = &self.league
        {
            cx.open_url(&self.item.check.page_url(league));
        }
    }
}
