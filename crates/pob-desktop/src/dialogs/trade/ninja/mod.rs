//! The prices of poe.ninja for the price check and the Database page: one source for the app, so
//! that one request runs at a time, the league of the prices, and the row that shows a price.

mod graph;
pub(crate) mod row;

use std::sync::Arc;

use gpui::{App, Global};
use pob_core::Game;
use pob_session::poe_ninja::prices::PoeNinjaPrices;
use pob_trade::Realm;

pub(crate) use self::row::{Ninja, NinjaFound};
use super::site::TradeSite;

/// The prices of poe.ninja of the app.
pub(crate) struct NinjaPrices(Arc<PoeNinjaPrices>);

impl Global for NinjaPrices {}

impl NinjaPrices {
    /// Makes `prices` the prices of the app.
    pub(crate) fn install(prices: Arc<PoeNinjaPrices>, cx: &mut App) {
        cx.set_global(Self(prices));
    }

    /// The prices. `None` when the app has no way to poe.ninja.
    pub(crate) fn get(cx: &App) -> Option<Arc<PoeNinjaPrices>> {
        Some(Arc::clone(&cx.try_global::<Self>()?.0))
    }
}

/// The league of the prices of a game.
pub(crate) enum PriceLeague {
    /// The list of the leagues loads.
    Loading,
    /// The league that the user chose, else the current one.
    Known(String),
    /// The list did not load, and the user chose no league.
    Unknown,
}

/// The league of the prices of `game`. `chosen` is the league of the overlay settings.
pub(crate) fn price_league(game: Game, chosen: Option<String>, cx: &mut App) -> PriceLeague {
    let choices = TradeSite::leagues(Realm::of_game(game)[0], cx);
    if choices.loading {
        return PriceLeague::Loading;
    }
    let league = if choices.error.is_some() {
        chosen
    } else {
        // A league that ended is not in the list, which has the current league first.
        chosen
            .filter(|league| choices.leagues.contains(league))
            .or_else(|| choices.leagues.into_iter().next())
    };
    league.map_or(PriceLeague::Unknown, PriceLeague::Known)
}
