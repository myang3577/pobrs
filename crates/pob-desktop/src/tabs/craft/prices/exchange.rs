//! "Get current prices": it reads the leagues and the currency exchange of the trade site when the
//! user clicks, and never before.

use std::sync::Arc;

use gpui::{Context, Div, SharedString, Task};
use pob_build::CancelToken;
use pob_session::crafting::prices::fetch_exchange_prices;
use pob_trade::{FALLBACK_LEAGUES, TradeError, league_choices};
use rubigo::{Button, IconName};

use super::PricesDialog;
use crate::dialogs::trade::site::TradeSite;
use crate::session::CancelableTask;
use crate::tabs::craft::header::warning;
use crate::widgets::form::muted;

/// The last request of the dialog. A closed dialog cancels it.
#[derive(Default)]
pub(super) enum Fetch {
    /// There was none.
    #[default]
    Idle,
    /// It runs.
    Running(#[expect(dead_code, reason = "A drop cancels the request.")] CancelableTask),
    /// It ended with this message.
    Done(SharedString),
    /// It failed for this reason.
    Failed(SharedString),
}

/// What the trade site has: its leagues, and the prices of one league.
struct Exchange {
    leagues: Vec<String>,
    league: String,
    prices: std::collections::BTreeMap<String, f64>,
}

impl Fetch {
    /// Removes the message of the last request, and stops a running one.
    pub(super) fn clear(&mut self) {
        *self = Self::Idle;
    }

    pub(super) fn render_message(&self, cx: &Context<PricesDialog>) -> Div {
        match self {
            Self::Idle => muted("Your prices replace those of the currency exchange.", cx),
            Self::Running(_) => muted("Reading the currency exchange…", cx),
            Self::Done(text) => muted(text.clone(), cx),
            Self::Failed(text) => warning("craft-prices-error", text.clone(), cx),
        }
    }
}

impl PricesDialog {
    pub(super) fn render_fetch_button(&self, cx: &Context<Self>) -> Button {
        Button::new("craft-prices-fetch", "Get current prices")
            .icon(IconName::Download)
            .disabled(matches!(self.fetch, Fetch::Running(_)))
            .tooltip("Reads the currency exchange of the trade site")
            .on_click(cx.listener(|dialog, _, _, cx| dialog.fetch(cx)))
    }

    /// Reads the prices of the chosen league, or of the newest one when there is no choice.
    fn fetch(&mut self, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let id = state.game();
        let Some(workbench) = state.workbench() else {
            return;
        };
        let game = Arc::clone(&workbench.game);
        let chosen = workbench.saved.league.clone();
        let realm = TradeSite::realm(id, cx);
        let Some(client) = TradeSite::client(id, cx) else {
            self.fetch = Fetch::Failed("The app has no way to the trade site.".into());
            cx.notify();
            return;
        };
        let cancel = CancelToken::new();
        let token = cancel.clone();
        let work = cx.background_executor().spawn(async move {
            let leagues = league_choices(&client.leagues(realm, &token)?);
            let league = chosen
                .or_else(|| leagues.first().cloned())
                .unwrap_or_else(|| FALLBACK_LEAGUES[0].to_owned());
            let prices = fetch_exchange_prices(&client, &game, realm, &league, &token)?;
            Ok(Exchange {
                leagues,
                league,
                prices,
            })
        });
        let task: Task<()> = cx.spawn(async move |dialog, cx| {
            let result = work.await;
            let _ = dialog.update(cx, |dialog, cx| dialog.finish_fetch(result, cx));
        });
        self.fetch = Fetch::Running(CancelableTask::new(cancel, task));
        cx.notify();
    }

    fn finish_fetch(&mut self, result: Result<Exchange, TradeError>, cx: &mut Context<Self>) {
        let exchange = match result {
            Ok(exchange) => exchange,
            Err(error) => {
                self.fetch = Fetch::Failed(error.to_string().into());
                cx.notify();
                return;
            }
        };
        let Exchange {
            leagues,
            league,
            prices,
        } = exchange;
        let count = prices.len();
        self.fetch = if count == 0 {
            // The old prices are better than none.
            Fetch::Failed(format!("The currency exchange has no prices for {league}.").into())
        } else {
            Fetch::Done(format!("Read {count} prices of {league}.").into())
        };
        self.state.update(cx, |state, cx| {
            state.set_leagues(leagues);
            let unit = state.prices().unit;
            state.change_saved(
                move |saved| {
                    let table = saved.prices.entry(league.clone()).or_default();
                    table.unit = unit;
                    if count > 0 {
                        table.set_exchange_prices(prices.clone());
                    }
                    saved.league = Some(league.clone());
                },
                cx,
            );
        });
    }
}
