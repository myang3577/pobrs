//! The price check of the item under the cursor: a card with the price of the exchange in the game,
//! or with the filters of the item and the cheapest listings of the trade site.

mod build;
mod fields;
mod filters;
mod listings;
mod preview;
mod related;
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
use pob_session::database::EntryId;
use pob_session::import::trade::price_check::{PriceCheck, PriceItemKind};
use pob_session::import::trade::related_items::RelatedGroup;
use pob_session::import::trade::{ExchangeItem, ExchangePrice};
use pob_session::poe_ninja::prices::{NinjaItem, PoeNinjaPrices};
use pob_session::views::items::clipboard::game_item::GameItem;
use pob_trade::{Realm, TradeClient};

use self::fields::FilterFields;
use self::preview::ListingHover;
pub(super) use self::related::{RELATED_WIDTH, RelatedPanel};
use self::search::{Found, Search, SearchFailure};
use self::uniques::UniqueChoice;
use super::Overlay;
use super::card::{CardContent, ListingPreview};
use super::item::{PointedItem, STILL_LOADING};
use crate::assets::asset_path;
use crate::dialogs::trade::ninja::{Ninja, NinjaFound, PriceLeague, price_league};
use crate::dialogs::trade::site::TradeSite;
use crate::session::CancelableTask;

/// The time in which the same search gets the listings that it found before.
const RESULT_AGE: Duration = Duration::from_mins(3);
/// The same time for the prices of related items. It is longer, because their searches start
/// without a click of the user, and the trade site permits only a number of searches in six hours.
const RELATED_RESULT_AGE: Duration = Duration::from_mins(30);

/// A search for an item, with the filters as the user set them.
#[derive(Clone)]
struct ItemCheck {
    check: PriceCheck,
    /// The paths of the icons of the filters.
    fact_icons: Vec<Option<SharedString>>,
}

impl ItemCheck {
    fn new(sessions: &Sessions, check: PriceCheck) -> Self {
        let filters = check.filters.iter();
        let fact_icons = filters.map(|filter| {
            let path = sessions.fact_icon_art(check.game, filter.icon?)?;
            Some(asset_path(check.game, &path).into())
        });
        let fact_icons = fact_icons.collect();
        Self { check, fact_icons }
    }
}

/// An item with its price check, before the search.
#[derive(Clone)]
pub(super) struct PricedItem {
    sessions: Sessions,
    ninja: Arc<PoeNinjaPrices>,
    item: GameItem,
    /// The search that shows.
    shown: ItemCheck,
    /// The other search of an item that has two: one for its stats, and one for its base.
    other: Option<ItemCheck>,
    /// The entry of the item in the Database.
    entry: Option<EntryId>,
    /// The data of pobrs does not have the item.
    is_new: bool,
    /// The unique items that an unidentified item can be, when there is more than one. The search
    /// starts after the user chose one.
    uniques: Vec<UniqueChoice>,
    /// The groups of items that the item belongs to.
    related: Vec<RelatedGroup>,
}

/// The user closed the price check.
pub(super) struct PriceClosed;

/// The user clicked the name of an item, which has this entry in the Database of the game.
#[derive(Clone)]
pub(super) struct OpenEntry(pub(super) Game, pub(super) EntryId);

/// The listing whose item should show beside the price check, or `None` to close it.
#[derive(Clone)]
pub(super) struct ListingPreviewChanged(pub(super) Option<ListingPreview>);

/// The price of the exchange in the game.
enum Exchange {
    Loading,
    Found(ExchangePrice),
    Failed,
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
    /// The related items, which the card shows beside the popup.
    related: Option<Entity<RelatedPanel>>,
    /// Whether the user opened **In your build**.
    shows_build: bool,
    listing_hover: ListingHover,
    scroll: ScrollHandle,
    task: Option<CancelableTask>,
    ninja_task: Option<Task<()>>,
    build_task: Option<CancelableTask>,
    /// The check of the unique item that the user chose. A new choice stops it.
    unique_task: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<PriceClosed> for PricePopup {}
impl EventEmitter<OpenEntry> for PricePopup {}
impl EventEmitter<ListingPreviewChanged> for PricePopup {}

impl PricedItem {
    /// Whether the item belongs to a group of related items.
    pub(super) const fn has_related(&self) -> bool {
        !self.related.is_empty()
    }

    /// The game of the item.
    pub(super) const fn game(&self) -> Game {
        self.shown.check.game
    }

    /// Whether the search for the base shows, and not the one for the stats.
    fn shows_base(&self) -> bool {
        matches!(
            self.shown.check.kind,
            PriceItemKind::Base | PriceItemKind::MapBase
        )
    }

    /// Shows the other search, when the item has one.
    fn swap_search(&mut self) {
        if let Some(other) = &mut self.other {
            std::mem::swap(&mut self.shown, other);
        }
    }

    /// The entry of the item in the Database.
    pub(super) const fn entry(&self) -> Option<&EntryId> {
        self.entry.as_ref()
    }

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
        let entry = sessions.item_entry(game, &item).ok().flatten();
        let is_new = sessions.lacks_game_item(game, &item);
        let related = sessions.related_items(game, &item);
        let base = sessions.base_price_check(game, &item).ok()?;
        let shown = ItemCheck::new(&sessions, check);
        let other = base.map(|base| ItemCheck::new(&sessions, base));
        Some(Self {
            sessions,
            ninja,
            item,
            shown,
            other,
            entry,
            is_new,
            uniques,
            related,
        })
    }
}

impl Overlay {
    /// Opens the price check of `item` over `game`.
    pub(super) fn check_price(
        &mut self,
        game: Game,
        item: Option<PointedItem>,
        cx: &mut Context<Self>,
    ) {
        let Some(PointedItem { item, at }) = item else {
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
                let content = priced.map_or(CardContent::Notice(STILL_LOADING), |item| {
                    CardContent::Price {
                        item,
                        at,
                        stays: false,
                    }
                });
                overlay.open_card(content, cx);
            });
        }));
    }
}

impl PricePopup {
    /// The price check of `item`, which searches at once.
    pub(super) fn new(item: PricedItem, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let game = item.game();
        let icon = item.sessions.game_item_art(game, &item.item);
        let mut subscriptions = vec![cx.observe_global::<TradeSite>(|popup, cx| {
            if popup.waits_for_league {
                popup.search(cx);
            }
        })];
        let fields = Self::filter_fields(&item, window, cx);
        let item_is_searched = item.uniques.is_empty();
        let on_exchange = item_is_searched && item.shown.check.kind == PriceItemKind::Named;
        let on_ninja = NinjaItem::of(game, &item.item).is_some();
        let related = RelatedPanel::new(&item).map(|panel| cx.new(|_| panel));
        subscriptions.extend(related.as_ref().map(|related| {
            cx.subscribe(related, |_, _, open: &OpenEntry, cx| cx.emit(open.clone()))
        }));
        let mut popup = Self {
            related,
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
            listing_hover: ListingHover::default(),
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

    /// The controls of each filter of the search that shows.
    fn filter_fields(
        item: &PricedItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<FilterFields> {
        let filters = item.shown.check.filters.iter().enumerate();
        filters
            .map(|(index, filter)| FilterFields::new(index, filter, window, cx))
            .collect()
    }

    /// Shows the search for the base of the item, or the one for its stats, and starts it. Each
    /// search keeps the changes of the user.
    pub(in crate::windows::overlay) fn show_base(
        &mut self,
        shows_base: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.item.shows_base() == shows_base {
            return;
        }
        self.clear_preview(cx);
        self.read_fields(cx);
        self.item.swap_search();
        self.fields = Self::filter_fields(&self.item, window, cx);
        // The listings of the search before would replace the new ones.
        self.task = None;
        self.search(cx);
    }

    /// The item, with the values that the user typed in the filters.
    pub(super) fn edited_item(&mut self, cx: &mut Context<Self>) -> PricedItem {
        self.read_fields(cx);
        self.item.clone()
    }

    /// The related items. `None` for an item without a group.
    pub(super) const fn related(&self) -> Option<&Entity<RelatedPanel>> {
        self.related.as_ref()
    }

    const fn realm(&self) -> Realm {
        Realm::of_game(self.item.shown.check.game)[0]
    }

    /// Turns the filter `index` on or off. A new value also turns it on.
    fn set_filter(&mut self, index: usize, on: bool, cx: &mut Context<Self>) {
        self.item.shown.check.filters[index].on = on;
        self.changed = true;
        cx.notify();
    }

    /// Turns the filter `index` on or off with its checkbox. A field that the user edited gives its
    /// value first, because a new value turns its filter on. A filter that needs a value and has
    /// none stays off.
    fn switch_filter(&mut self, index: usize, on: bool, cx: &mut Context<Self>) {
        self.read_fields(cx);
        let on = on && self.item.shown.check.filters[index].has_effect();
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

    /// The league of the settings, else the current league. `None` while the list of the leagues
    /// loads.
    fn find_league(&self, cx: &mut App) -> Option<Result<String, SearchFailure>> {
        let game = self.item.shown.check.game;
        let settings = self.item.sessions.overlay();
        let chosen = settings.league(game).map(str::to_owned);
        match price_league(game, chosen, cx) {
            PriceLeague::Loading => None,
            PriceLeague::Known(league) => Some(Ok(league)),
            PriceLeague::Unknown => Some(Err(SearchFailure::NoLeague)),
        }
    }

    /// Searches again, because the user asks for it.
    pub(in crate::windows::overlay) fn search_again(&mut self, cx: &mut Context<Self>) {
        TradeSite::retry_leagues(self.realm(), cx);
        if let Some(related) = &self.related {
            related.update(cx, |related, _| related.allow_reload());
        }
        self.search(cx);
    }

    /// Gets the price of the exchange, or else searches the trade site with the filters.
    fn search(&mut self, cx: &mut Context<Self>) {
        self.clear_preview(cx);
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
                self.fail(failure, cx);
                return;
            }
        };
        self.league = Some(league.clone());
        let Some(client) = TradeSite::client(self.item.shown.check.game, cx) else {
            self.fail(SearchFailure::Offline, cx);
            return;
        };
        if self.exchange.is_some() {
            self.ask_exchange(client.clone(), league.clone(), cx);
        } else {
            self.ask_ninja(league.clone(), cx);
            self.search_trade_site(client.clone(), league.clone(), cx);
        }
        // The price of the item itself comes first.
        if let Some(related) = &self.related {
            related.update(cx, |related, cx| related.load(client, league, cx));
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

    fn fail(&mut self, failure: SearchFailure, cx: &mut Context<Self>) {
        if let Some(related) = &self.related {
            related.update(cx, RelatedPanel::fail);
        }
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
        let game = self.item.shown.check.game;
        let PricedItem {
            sessions,
            ninja,
            item,
            ..
        } = self.item.clone();
        let price = cx.background_spawn(async move {
            let item = NinjaItem::of(game, &item)?;
            let price = ninja.price(game, &league, &item).ok().flatten()?;
            let art = sessions.currency_art(game, price.price.currency.id());
            let art = art.map(|path| SharedString::from(asset_path(game, &path)));
            Some(NinjaFound { price, art })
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
            body: self.item.shown.check.body(),
            has_filters: self.item.shown.check.filters.iter().any(|filter| filter.on),
        };
        if let Some(found) = search.recent(RESULT_AGE, cx) {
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
                popup.clear_preview(cx);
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
            cx.open_url(&self.item.shown.check.page_url(league));
        }
    }
}
