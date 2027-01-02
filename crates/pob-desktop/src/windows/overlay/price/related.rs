//! The panel beside a price check with the items that belong to the checked item: what a boss key
//! leads to, the other parts of a set, or the tiers of a currency.

use std::collections::HashMap;
use std::sync::Arc;

use gpui::{
    AnyElement, App, AppContext, Context, Div, EventEmitter, IntoElement, ParentElement, Render,
    ScrollHandle, SharedString, Styled, Task, Window, div, prelude::*, px, relative,
};
use pob_build::CancelToken;
use pob_core::Game;
use pob_session::Sessions;
use pob_session::import::trade::related_items::{
    RelatedGroup, RelatedItem, RelatedPriceSites, Unidentified,
};
use pob_session::poe_ninja::prices::PoeNinjaPrices;
use pob_trade::{PriceCurrency, Realm, TradeClient};
use rubigo::{Scrollbar, Theme, scroll_y};

use super::search::Search;
use super::view::{PriceSize, entry_link, heading, muted, name_color, price};
use super::{OpenEntry, PricedItem, RELATED_RESULT_AGE};
use crate::assets::asset_path;
use crate::assets::item_art::render_item_art_thumb;
use crate::session::CancelableTask;

/// The width of the panel.
pub(in crate::windows::overlay) const RELATED_WIDTH: f32 = 300.;
/// The space on the left and the right side of a row.
const SIDE: f32 = 12.;
/// The height of an item, and of a price below an item.
const ITEM_HEIGHT: f32 = 32.;
const PRICE_HEIGHT: f32 = 24.;
/// The size of the art of an item.
const ART_SIZE: f32 = 26.;
/// The space between the art and the name.
const GAP: f32 = 8.;

/// The name and the variant of an item, which have one price in all groups.
type ItemKey = (&'static str, Option<&'static str>);

const fn key(item: &RelatedItem) -> ItemKey {
    (item.name, item.variant)
}

/// The price of an item.
#[derive(Clone, PartialEq)]
enum RelatedPrice {
    Loading,
    /// The trade site lets the app search again in this number of seconds.
    Waiting(i64),
    /// The amount, and the short trade ID of the currency.
    Found(f64, SharedString),
    Absent,
}

/// The items that belong to the item of a price check.
pub(in crate::windows::overlay) struct RelatedPanel {
    sessions: Sessions,
    ninja: Arc<PoeNinjaPrices>,
    game: Game,
    groups: Vec<RelatedGroup>,
    prices: HashMap<ItemKey, RelatedPrice>,
    /// The prices of the unidentified copies.
    unidentified: HashMap<ItemKey, RelatedPrice>,
    scroll: ScrollHandle,
    tasks: Vec<CancelableTask>,
}

impl EventEmitter<OpenEntry> for RelatedPanel {}

impl RelatedPanel {
    /// The panel of `item`. `None` for an item without a group.
    pub(super) fn new(item: &PricedItem) -> Option<Self> {
        let groups = item.related.clone();
        (!groups.is_empty()).then(|| Self {
            sessions: item.sessions.clone(),
            ninja: Arc::clone(&item.ninja),
            game: item.shown.check.game,
            groups,
            prices: HashMap::new(),
            unidentified: HashMap::new(),
            scroll: ScrollHandle::new(),
            tasks: Vec::new(),
        })
    }

    /// Each item one time.
    fn items(&self) -> Vec<RelatedItem> {
        let mut items: Vec<RelatedItem> = Vec::new();
        for item in self
            .groups
            .iter()
            .flat_map(|group| group.items.iter().chain(&group.leads_to))
        {
            if !items.iter().any(|known| key(known) == key(item)) {
                items.push(item.clone());
            }
        }
        items
    }

    /// Gets the prices in `league` one time.
    pub(super) fn load(&mut self, client: TradeClient, league: String, cx: &mut Context<Self>) {
        if !self.tasks.is_empty() {
            return;
        }
        let searches = self.groups.iter().flat_map(|group| &group.leads_to);
        let searches: Vec<_> = searches
            .filter_map(|item| Some((key(item), item.unidentified_search(self.game)?)))
            .collect();
        for (item, body) in searches {
            let search = Search {
                client: client.clone(),
                realm: Realm::of_game(self.game)[0],
                league: league.clone(),
                body,
                has_filters: true,
            };
            self.search_unidentified(item, search, cx);
        }
        self.load_prices(client, league, cx);
    }

    /// Lets the next [`Self::load`] get the prices again. The known prices stay until then.
    pub(super) fn allow_reload(&mut self) {
        self.tasks.clear();
    }

    /// Shows that no price comes, because the app does not know the league or the site.
    pub(super) fn fail(&mut self, cx: &mut Context<Self>) {
        for item in self.items() {
            self.prices
                .entry(key(&item))
                .or_insert(RelatedPrice::Absent);
            self.unidentified
                .entry(key(&item))
                .or_insert(RelatedPrice::Absent);
        }
        cx.notify();
    }

    /// Puts the drops with a price for an unidentified copy first, then the most expensive ones.
    fn sort_drops(&mut self) {
        let rank = |item: &RelatedItem| {
            let (in_divines, amount) = match self.prices.get(&key(item)) {
                // A price of one Divine Orb or more is in Divine Orbs.
                Some(RelatedPrice::Found(amount, currency)) => {
                    (currency == PriceCurrency::Divine.id(), *amount)
                }
                _ => (false, 0.0),
            };
            (item.unidentified.is_some(), in_divines, amount)
        };
        for group in &mut self.groups {
            group.leads_to.sort_by(|one, other| {
                let (one, other) = (rank(one), rank(other));
                let currency = (other.0, other.1).cmp(&(one.0, one.1));
                currency.then(other.2.total_cmp(&one.2))
            });
        }
    }

    fn load_prices(&mut self, client: TradeClient, league: String, cx: &mut Context<Self>) {
        let items = self.items();
        let keys: Vec<ItemKey> = items.iter().map(key).collect();
        let (sessions, ninja) = (self.sessions.clone(), Arc::clone(&self.ninja));
        let cancel = CancelToken::new();
        let token = cancel.clone();
        let (sender, prices) = async_channel::unbounded();
        let work = cx.background_spawn(async move {
            let sites = RelatedPriceSites {
                exchange: &client,
                ninja: &ninja,
                league: &league,
            };
            sessions.related_prices(sites, &items, &token, |index, price| {
                let _ = sender.try_send((index, price));
            });
        });
        let task = cx.spawn(async move |panel, cx| {
            // The channel closes after the last price.
            while let Ok((index, price)) = prices.recv().await {
                let price = price.map_or(RelatedPrice::Absent, |price| {
                    RelatedPrice::Found(price.amount, price.currency.id().into())
                });
                let _ = panel.update(cx, |panel, cx| {
                    panel.prices.insert(keys[index], price);
                    cx.notify();
                });
            }
            work.await;
            // Before the last price, the rows would move more than one time.
            let _ = panel.update(cx, |panel, cx| {
                panel.sort_drops();
                cx.notify();
            });
        });
        self.tasks.push(CancelableTask::new(cancel, task));
    }

    /// Gets the price of the cheapest unidentified copy of `item`.
    fn search_unidentified(&mut self, item: ItemKey, search: Search, cx: &mut Context<Self>) {
        let cancel = CancelToken::new();
        let recent = search.recent(RELATED_RESULT_AGE, cx);
        let is_new = recent.is_none();
        let (waits, waited) = async_channel::unbounded();
        let result = match recent {
            Some(found) => Task::ready(Ok(found)),
            None => search.start(waits, cancel.clone(), cx),
        };
        let task = cx.spawn(async move |panel, cx| {
            // The channel closes at the end of the search.
            while let Ok(seconds) = waited.recv().await {
                let price = match seconds {
                    0 => RelatedPrice::Loading,
                    seconds => RelatedPrice::Waiting(seconds),
                };
                let _ = panel.update(cx, |panel, cx| {
                    panel.unidentified.insert(item, price);
                    cx.notify();
                });
            }
            let result = result.await;
            let _ = panel.update(cx, |panel, cx| {
                let price = result.ok().and_then(|found| {
                    let cheapest = found
                        .listings
                        .iter()
                        .find_map(|listing| listing.price.clone());
                    // A known answer keeps its time, so that it becomes too old.
                    if is_new {
                        search.keep(&found, cx);
                    }
                    cheapest
                });
                let price = price.map_or(RelatedPrice::Absent, |price| {
                    RelatedPrice::Found(price.amount, price.currency.into())
                });
                panel.unidentified.insert(item, price);
                cx.notify();
            });
        });
        self.tasks.push(CancelableTask::new(cancel, task));
    }

    fn price(
        &self,
        found: Option<&RelatedPrice>,
        id: String,
        window: &Window,
        cx: &mut App,
    ) -> Div {
        match found {
            None | Some(RelatedPrice::Loading) => muted("…", cx),
            Some(RelatedPrice::Waiting(seconds)) => muted(format!("Wait {seconds}s"), cx),
            Some(RelatedPrice::Absent) => muted("–", cx),
            Some(RelatedPrice::Found(amount, currency)) => {
                let found = (*amount, currency.as_ref());
                price(
                    &self.sessions,
                    self.game,
                    found,
                    PriceSize::Short,
                    window,
                    cx,
                )
                .debug_selector(move || id)
            }
        }
        .flex_none()
    }

    /// An item with its price. The price of an unidentified copy is in a line below it.
    fn item(
        &self,
        group: &'static str,
        item: &RelatedItem,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = item.name;
        let price_id = format!("related-price: {id}");
        let price = self.price(self.prices.get(&key(item)), price_id, window, cx);
        let art = item.art.as_ref().and_then(|path| {
            let path = asset_path(self.game, path).into();
            render_item_art_thumb(&path, ART_SIZE, window, cx)
        });
        let hidden = item.unidentified.map(|copies| {
            let hidden_id = format!("related-unidentified-price: {id}");
            let hidden = self.price(self.unidentified.get(&key(item)), hidden_id, window, cx);
            let label = match copies {
                Unidentified::AnyLevel => "Unidentified".to_owned(),
                Unidentified::FromLevel(level) => format!("Unidentified, item level {level}+"),
            };
            (label, hidden)
        });
        let color = name_color(item.rarity, cx);
        let name = match item.variant {
            Some(variant) => format!("{} ({variant})", item.name),
            None => item.name.to_owned(),
        };
        let theme = Theme::get(cx);
        let art = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(ART_SIZE))
            .children(art);
        let label = name.clone();
        let name = div().flex_1().min_w_0().text_color(color).child(name);
        let name = match item.entry.clone() {
            Some(entry) => {
                let open = OpenEntry(self.game, entry);
                // The same item can be in two groups.
                let link_id = format!("related-open: {group}: {label}");
                entry_link(name, link_id, &label, cx)
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(open.clone())))
                    .into_any_element()
            }
            None => name.into_any_element(),
        };
        let row = div()
            .flex()
            .items_center()
            .gap(px(GAP))
            .min_h(px(ITEM_HEIGHT))
            .px(px(SIDE))
            .child(art)
            .child(name);
        let Some((label, hidden)) = hidden else {
            return row
                .debug_selector(move || format!("related: {id}"))
                .when(item.is_checked, |row| row.bg(theme.colors.selection_fill))
                .child(price);
        };
        let line = |label: String, price: Div| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .h(px(PRICE_HEIGHT))
                .pl(px(SIDE + ART_SIZE + GAP))
                .pr(px(SIDE))
                .child(muted(label, cx))
                .child(price)
        };
        div()
            .debug_selector(move || format!("related: {id}"))
            .py(px(4.))
            .bg(theme.colors.background)
            .child(row)
            .child(line("Identified".to_owned(), price))
            .child(line(label, hidden))
    }

    fn group(
        &self,
        group: &RelatedGroup,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let title = |title, cx: &App| {
            let title = heading(title, None, cx).px(px(SIDE)).pt(px(10.)).pb(px(4.));
            title.flex_none().into_any_element()
        };
        let mut parts = vec![title(group.title, cx)];
        let leads_to = (!group.leads_to.is_empty()).then(|| title("Leads to", cx));
        let mut item = |item| {
            self.item(group.title, item, window, cx)
                .flex_none()
                .into_any_element()
        };
        parts.extend(group.items.iter().map(&mut item));
        parts.extend(leads_to);
        parts.extend(group.leads_to.iter().map(item));
        parts
    }
}

impl Render for RelatedPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut parts = Vec::new();
        for group in &self.groups {
            parts.extend(self.group(group, window, cx));
        }
        let parts = scroll_y("related-parts", &self.scroll, cx)
            .size_full()
            .border_0()
            .pb(px(8.))
            .children(parts);
        let bar = Scrollbar::vertical("related-scrollbar", &self.scroll).overlay();
        div()
            .debug_selector(|| "related-items".to_owned())
            .relative()
            .size_full()
            .text_size(Theme::get(cx).text.small)
            .line_height(relative(1.3))
            .child(parts)
            .child(bar)
    }
}
