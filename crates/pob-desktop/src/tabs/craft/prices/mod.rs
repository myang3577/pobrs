//! The Prices dialog: what the crafting items and the base cost in one league, and the chances of
//! the modifier counts that the game client does not hold. It uses the network only when the user
//! asks for the current prices.

mod assumptions;
mod exchange;
mod rows;

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, AppContext, Context, Div, Entity, Focusable, IntoElement, ParentElement, Render, Styled,
    Subscription, Task, UniformListScrollHandle, Window, div, px,
};
use pob_session::crafting::prices::{PriceRow, PriceTable, PriceUnit, items_for};
use pob_trade::FALLBACK_LEAGUES;
use rubigo::{Button, IconName, Modal, Select, SelectEntry, SelectEvent, TextInput};

use self::assumptions::AssumptionFields;
use self::exchange::Fetch;
use self::rows::PriceField;
use super::shared::pick_list::closes;
use super::state::CraftState;
use crate::widgets::form::muted;
use crate::widgets::form::view_switch::view_switch;

/// Width of the dialog.
const DIALOG_WIDTH: f32 = 720.;
/// Width of the list of leagues.
const LEAGUE_WIDTH: f32 = 220.;

/// The dialog.
struct PricesDialog {
    state: Entity<CraftState>,
    leagues: Vec<String>,
    league: Entity<Select>,
    search: Entity<TextInput>,
    /// Whether the list has every item, and not only those for the item on the page.
    all_items: bool,
    /// `BaseItemTypes.Id` of the items for the item on the page, or `None` while they load.
    items: Option<BTreeSet<String>>,
    _items: Task<()>,
    rows: Rc<[PriceRow]>,
    /// The fields of the rows that the list drew, by `BaseItemTypes.Id`.
    fields: BTreeMap<String, PriceField>,
    /// The unit that the user chose while there is no league. The league gets it.
    unit: Option<PriceUnit>,
    fetch: Fetch,
    assumptions: AssumptionFields,
    scroll: UniformListScrollHandle,
    _subscriptions: [Subscription; 3],
}

/// Opens the dialog for the game of the page. It needs an item on the page.
pub(super) fn open_prices(state: &Entity<CraftState>, window: &mut Window, cx: &mut App) {
    if state.read(cx).bench().is_none() {
        return;
    }
    let dialog = cx.new(|cx| PricesDialog::new(state.clone(), window, cx));
    state.update(cx, |state, cx| state.open_dialog(dialog, cx));
}

impl PricesDialog {
    fn new(state: Entity<CraftState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let league = cx.new(|cx| {
            Select::new("craft-prices-league", Vec::new(), cx)
                .placeholder("No league")
                .aria_label("League")
        });
        let search = cx.new(|cx| {
            TextInput::search(window, cx)
                .placeholder("Search the items")
                .aria_label("Search the items")
        });
        let subscriptions = [
            cx.observe(&state, |dialog: &mut Self, _, cx| dialog.sync(cx)),
            cx.subscribe(&league, |dialog, _, event, cx| {
                if let SelectEvent::Change(at) = *event
                    && let Some(league) = dialog.leagues.get(at).cloned()
                {
                    dialog.choose_league(league, cx);
                }
            }),
            cx.subscribe(&search, |dialog, _, _, cx| {
                dialog.scroll.scroll_to_item(0, gpui::ScrollStrategy::Top);
                dialog.sync(cx);
            }),
        ];
        let items = Self::load_items(&state, cx);
        let assumptions = AssumptionFields::new(&state, window, cx);
        let mut dialog = Self {
            state,
            leagues: Vec::new(),
            league,
            search,
            all_items: false,
            items: None,
            _items: items,
            rows: Rc::default(),
            fields: BTreeMap::new(),
            unit: None,
            fetch: Fetch::default(),
            assumptions,
            scroll: UniformListScrollHandle::new(),
            _subscriptions: subscriptions,
        };
        dialog.sync(cx);
        dialog
    }

    /// Reads the items for the item on the page in the background.
    fn load_items(state: &Entity<CraftState>, cx: &Context<Self>) -> Task<()> {
        let state = state.read(cx);
        let bench = state.bench();
        let Some((game, item)) = bench.map(|own| (Arc::clone(own.game()), own.item().clone()))
        else {
            return Task::ready(());
        };
        let request = state
            .session()
            .read(cx)
            .query(move |_| Ok(items_for(&game, &item)), cx);
        cx.spawn(async move |dialog, cx| {
            let items = request.await.unwrap_or_default();
            let _ = dialog.update(cx, |dialog, cx| {
                dialog.items = Some(items);
                dialog.sync(cx);
            });
        })
    }

    /// Shows the saved prices, leagues, and assumptions.
    fn sync(&mut self, cx: &mut Context<Self>) {
        self.sync_leagues(cx);
        let search = self.search.read(cx).text().clone();
        let Some(workbench) = self.state.read(cx).workbench() else {
            return;
        };
        if workbench.saved.league.is_some() {
            self.unit = None;
        }
        let only = (!self.all_items).then_some(self.items.as_ref()).flatten();
        self.rows = if self.all_items || only.is_some() {
            self.prices(cx).rows(&workbench.game, &search, only).into()
        } else {
            Rc::default()
        };
        self.sync_fields(cx);
        let assumptions = self.state.read(cx).assumptions();
        self.assumptions.sync(assumptions.as_ref(), cx);
        cx.notify();
    }

    fn sync_leagues(&mut self, cx: &mut Context<Self>) {
        let Some(workbench) = self.state.read(cx).workbench() else {
            return;
        };
        let saved = &workbench.saved;
        let mut leagues = workbench.leagues.clone();
        let fallback = FALLBACK_LEAGUES.map(str::to_owned);
        for league in saved.prices.keys().chain(&saved.league).chain(&fallback) {
            if !leagues.contains(league) {
                leagues.push(league.clone());
            }
        }
        let chosen = saved.league.as_ref();
        let chosen = chosen.and_then(|own| leagues.iter().position(|league| league == own));
        self.league.update(cx, |select, cx| {
            if leagues != self.leagues {
                let entries = leagues.iter().map(SelectEntry::option).collect();
                select.set_entries(entries, cx);
                self.leagues = leagues;
            }
            select.set_selected(chosen, cx);
        });
    }

    /// Shows the prices of `league`. The unit stays.
    fn choose_league(&mut self, league: String, cx: &mut Context<Self>) {
        self.fetch.clear();
        let unit = self.prices(cx).unit;
        self.state.update(cx, |state, cx| {
            state.change_saved(
                move |saved| {
                    let prices = saved.prices.entry(league.clone());
                    prices.or_default().unit = unit;
                    saved.league = Some(league.clone());
                },
                cx,
            );
        });
    }

    /// The prices of the chosen league in the unit that the dialog shows.
    fn prices(&self, cx: &App) -> PriceTable {
        let mut prices = self.state.read(cx).prices();
        prices.unit = self.unit.unwrap_or(prices.unit);
        prices
    }

    /// Shows the prices in `unit`. Without a league it stays in the dialog, because it must not
    /// choose one.
    fn choose_unit(&mut self, unit: PriceUnit, cx: &mut Context<Self>) {
        let workbench = self.state.read(cx).workbench();
        if workbench.is_some_and(|own| own.saved.league.is_some()) {
            self.change_prices(move |prices| prices.unit = unit, cx);
        } else {
            self.unit = Some(unit);
            self.sync(cx);
        }
    }

    fn change_prices(
        &self,
        change: impl Fn(&mut PriceTable) + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        self.state
            .update(cx, |state, cx| state.change_prices(change, cx));
    }

    fn render_controls(&self, cx: &Context<Self>) -> Div {
        let unit = self.prices(cx).unit;
        let units = PriceUnit::ALL.map(|own| {
            let id = format!("craft-prices-unit-{own:?}").to_lowercase();
            let button = Button::new(id, format!("{}s", own.name()))
                .on_click(cx.listener(move |dialog, _, _, cx| dialog.choose_unit(own, cx)));
            (button, own == unit)
        });
        let row = || div().flex().flex_wrap().items_center().gap(px(10.));
        row()
            .child(muted("League", cx))
            .child(div().w(px(LEAGUE_WIDTH)).child(self.league.clone()))
            .child(self.render_fetch_button(cx))
            .child(div().flex_1())
            .child(view_switch(units, cx).flex_none())
    }

    fn render_filter(&self, cx: &Context<Self>) -> Div {
        let views = [(false, "item", "For this item"), (true, "all", "All items")];
        let views = views.map(|(all, id, label)| {
            let button = Button::new(format!("craft-prices-show-{id}"), label).on_click(
                cx.listener(move |dialog, _, _, cx| {
                    dialog.all_items = all;
                    dialog.scroll.scroll_to_item(0, gpui::ScrollStrategy::Top);
                    dialog.sync(cx);
                }),
            );
            (button, all == self.all_items)
        });
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(div().flex_1().min_w_0().child(self.search.clone()))
            .child(view_switch(views, cx).flex_none())
    }
}

impl Render for PricesDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Modal::new("craft-prices", "Prices and assumptions")
            .w(px(DIALOG_WIDTH))
            .initial_focus(self.search.focus_handle(cx))
            .on_close(closes(&self.state.downgrade()))
            .child(self.render_controls(cx))
            .child(self.fetch.render_message(cx))
            .child(self.render_filter(cx))
            .child(self.render_rows(cx))
            .child(self.assumptions.render(&self.state, cx))
    }
}

/// The icon of the button that opens the dialog.
pub(super) fn prices_button(id: &'static str) -> Button {
    Button::new(id, "Prices").icon(IconName::Coins).compact()
}
