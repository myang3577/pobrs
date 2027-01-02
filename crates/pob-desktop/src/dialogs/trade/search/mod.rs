//! The trade search of the Items tab ("Trade for these items" of upstream `TradeQuery.lua`): a
//! row for each slot, jewel socket, and unique item that upstream lists. "Find best" weighs the
//! mods of the slot, searches the trade site, and rates the listings in the build.
//!
//! Upstream controls that the dialog leaves out: the item set (the search uses the active set),
//! the login, the pasted trade address, the number of fetched pages (2), the per-search popup
//! with the required and blocked mods, sockets, links, level, and account, and "Include all
//! Watcher's Eye mods".

mod controls;
mod render;
mod run;

use std::collections::BTreeMap;
use std::sync::Arc;

use gpui::{App, AppContext, Context, Entity, EventEmitter, Subscription, Task, Window};
use pob_build::trade::{TradeItemBase, TradeListingRating, TradeTarget};
use pob_core::Game;
use pob_trade::{CurrencyRates, Realm, TradeListing, TradeSortMode, sort_listings};
use rubigo::{Select, SelectEntry, SelectOption};
use serde_json::Value;

use self::controls::SearchControls;
pub(crate) use self::controls::SearchSettings;
use super::TradeDialogClosed;
use super::site::TradeSite;
use super::site_controls::{SiteChanged, SiteControls};
use crate::session::{CancelableTask, SessionController};
use pob_session::views::items::card::ItemDisplay;

/// A slot, a jewel socket, or a unique item that the dialog searches for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TradeSearchRow {
    /// Label of the row, such as `Helmet` or `Watcher's Eye`.
    pub(crate) label: String,
    /// What the row searches for.
    pub(crate) target: TradeTarget,
}

/// An item that a search found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TradeResult {
    /// The item text.
    pub(crate) text: String,
    /// The base of the item.
    pub(crate) base: TradeItemBase,
    /// The price as text.
    pub(crate) price: String,
}

/// The items that a search found, for the page that opened the dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TradeResults {
    /// What the search was for.
    pub(crate) target: TradeTarget,
    /// The items that fit. Empty when the search found none.
    pub(crate) items: Vec<TradeResult>,
}

/// What a row does now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Idle,
    Weighing,
    Searching,
    Rating,
}

impl Stage {
    const fn label(self) -> Option<&'static str> {
        match self {
            Self::Idle => None,
            Self::Weighing => Some("Weighing mods…"),
            Self::Searching => Some("Searching…"),
            Self::Rating => Some("Rating items…"),
        }
    }
}

/// The rated listings of a search.
struct Results {
    realm: Realm,
    league: String,
    /// The API body of the search, for the page of one listing.
    body: Value,
    /// Listings that fit the place of the search, with their ratings.
    rated: Vec<(TradeListing, TradeListingRating)>,
    /// Indexes of `rated` in the order of the sort.
    order: Vec<usize>,
    /// ID of the listing that the user chose, which a new sort keeps. `None` chooses the first
    /// listing of the sort.
    chosen: Option<String>,
    /// What the user needs to know about the results.
    note: Option<&'static str>,
}

impl Results {
    /// The items that fit.
    fn items(&self) -> Vec<TradeResult> {
        self.rated
            .iter()
            .map(|(listing, rating)| TradeResult {
                text: rating.item_text.clone(),
                base: rating.base.clone(),
                price: price_text(listing),
            })
            .collect()
    }

    /// Position in `order` of the chosen listing.
    fn chosen_position(&self) -> usize {
        self.chosen
            .as_ref()
            .and_then(|id| {
                self.order.iter().position(|&at| {
                    self.rated
                        .get(at)
                        .is_some_and(|(listing, _)| listing.id == *id)
                })
            })
            .unwrap_or(0)
    }

    fn chosen(&self) -> Option<&(TradeListing, TradeListingRating)> {
        self.rated.get(*self.order.get(self.chosen_position())?)
    }

    /// Chooses the listing at `position` in `order`.
    fn choose(&mut self, position: usize) {
        self.chosen = self
            .order
            .get(position)
            .and_then(|&at| self.rated.get(at))
            .map(|(listing, _)| listing.id.clone());
    }
}

/// The state of one row.
struct RowState {
    row: TradeSearchRow,
    stage: Stage,
    results: Option<Results>,
    /// The page of the search on the trade site.
    page: Option<String>,
    notice: Option<String>,
    select: Entity<Select>,
    task: Option<CancelableTask>,
    _subscription: Subscription,
}

/// The trade search dialog.
pub(crate) struct TradeSearchDialog {
    session: Entity<SessionController>,
    game: Game,
    site: Entity<SiteControls>,
    controls: SearchControls,
    rows: Vec<RowState>,
    /// The row whose chosen listing the preview shows.
    focused: Option<usize>,
    /// The name of each currency base type, for the currency rates.
    currency_names: BTreeMap<String, String>,
    notice: Option<String>,
    _load: Task<()>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<TradeDialogClosed> for TradeSearchDialog {}
impl EventEmitter<TradeResults> for TradeSearchDialog {}

impl TradeSearchDialog {
    /// The dialog of `rows` of the active build of `session`, which starts with `settings`.
    pub(crate) fn new(
        session: Entity<SessionController>,
        game: Game,
        rows: Vec<TradeSearchRow>,
        settings: SearchSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let site = cx.new(|cx| SiteControls::new(game, cx));
        let controls = SearchControls::new(game, settings, window, cx);
        let rows = rows
            .into_iter()
            .enumerate()
            .map(|(index, row)| Self::row_state(index, row, cx))
            .collect();
        let names = session.read(cx).query(
            move |session| Ok(session.trade_data(game)?.currency_names.clone()),
            cx,
        );
        let load = cx.spawn(async move |this, cx| {
            let names = names.await;
            let _ = this.update(cx, |this, cx| {
                this.currency_names = names.unwrap_or_default();
                this.resort(cx);
            });
        });
        let subscriptions = vec![
            cx.subscribe(&site, |this, _, _: &SiteChanged, cx| this.resort(cx)),
            cx.observe_global::<TradeSite>(Self::resort),
        ];
        Self {
            session,
            game,
            site,
            controls,
            rows,
            focused: None,
            currency_names: BTreeMap::new(),
            notice: None,
            _load: load,
            _subscriptions: subscriptions,
        }
    }

    /// What the user chose in the controls.
    pub(crate) fn settings(&self, cx: &App) -> SearchSettings {
        self.controls.settings(cx)
    }

    fn row_state(index: usize, row: TradeSearchRow, cx: &mut Context<Self>) -> RowState {
        let select = cx.new(|cx| {
            Select::new(("trade-results", index), Vec::new(), cx)
                .aria_label(format!("Results for {}", row.label))
                .placeholder("No results")
        });
        let subscription = cx.subscribe(&select, move |this, _, event, cx| {
            if let rubigo::SelectEvent::Change(chosen) = event {
                if let Some(results) = &mut this.rows[index].results {
                    results.choose(*chosen);
                }
                this.focused = Some(index);
                cx.notify();
            }
        });
        RowState {
            row,
            stage: Stage::Idle,
            results: None,
            page: None,
            notice: None,
            select,
            task: None,
            _subscription: subscription,
        }
    }

    /// The currency rates of the chosen realm, which a sort by price needs. The first call
    /// fetches them.
    fn request_rates(&self, cx: &mut Context<Self>) -> Option<Arc<CurrencyRates>> {
        if self.currency_names.is_empty() {
            return None;
        }
        let realm = self.site.read(cx).realm(cx);
        TradeSite::rates(realm, &self.currency_names, cx)
    }

    /// Sorts the results of each row again, after a change of the sort or of the rates. Each row
    /// keeps its chosen listing.
    fn resort(&mut self, cx: &mut Context<Self>) {
        let mode = self.controls.sort(cx);
        let rates = if mode.uses_prices() {
            self.request_rates(cx)
        } else {
            None
        };
        let mut missing_rates = false;
        for index in 0..self.rows.len() {
            let Some(results) = &mut self.rows[index].results else {
                continue;
            };
            let listings: Vec<TradeListing> = results
                .rated
                .iter()
                .map(|(listing, _)| listing.clone())
                .collect();
            let weights: Vec<f64> = results
                .rated
                .iter()
                .map(|(_, rating)| rating.weight)
                .collect();
            let league = results.league.clone();
            let divines = |price: &pob_trade::TradePrice| {
                rates
                    .as_ref()?
                    .to_divines(&league, &price.currency, price.amount)
            };
            let order = sort_listings(mode, &listings, &weights, divines).unwrap_or_else(|| {
                missing_rates = true;
                sort_listings(TradeSortMode::StatValue, &listings, &weights, divines)
                    .unwrap_or_default()
            });
            results.order = order;
            self.sync_results(index, cx);
        }
        self.notice = missing_rates.then(|| {
            "Currency rates aren't available yet, so results are sorted by stat value instead."
                .to_owned()
        });
        cx.notify();
    }

    /// Shows the results of row `index` in its drop-down.
    fn sync_results(&mut self, index: usize, cx: &mut Context<Self>) {
        let state = &self.rows[index];
        let (entries, chosen): (Vec<SelectEntry>, Option<usize>) = match &state.results {
            Some(results) => (
                results
                    .order
                    .iter()
                    .filter_map(|&at| results.rated.get(at))
                    .map(|(listing, rating)| result_entry(listing, rating))
                    .collect(),
                Some(results.chosen_position()),
            ),
            None => (Vec::new(), None),
        };
        state.select.update(cx, |select, cx| {
            select.set_entries(entries, cx);
            select.set_selected(chosen, cx);
        });
    }
}

/// The name of an item text.
fn item_name(text: &str) -> String {
    ItemDisplay::parse(text, None).name
}

/// `2 divine` of a price, or `no price`.
fn price_text(listing: &TradeListing) -> String {
    listing.price.as_ref().map_or_else(
        || "no price".to_owned(),
        |price| {
            format!(
                "{} {}",
                pob_format::localize_number(&price.amount.to_string()),
                price.currency
            )
        },
    )
}

/// The drop-down entry of a rated listing: its name and price, with its score.
fn result_entry(listing: &TradeListing, rating: &TradeListingRating) -> SelectEntry {
    let mut option = SelectOption::new(format!(
        "{} ({})",
        item_name(&rating.item_text),
        price_text(listing)
    ));
    option.detail = pob_build::trade::score_percent(&rating.changes)
        .map(|score| format!("{score:+.1}%").into());
    SelectEntry::Option(option)
}

/// Whether the app can search the trade site.
fn has_site(cx: &App) -> bool {
    cx.has_global::<TradeSite>()
}

#[cfg(test)]
mod tests;
