//! The trade site for the trade dialogs: one client of each game, so that the rate limits hold
//! for every search of the app, the leagues of each realm, the currency rates, and the realm,
//! league, and listing status that the user chose last.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use gpui::{App, Global, Task};
use pob_build::CancelToken;
use pob_build::trade::TradeStatus;
use pob_core::Game;
use pob_trade::{
    CurrencyRates, FALLBACK_LEAGUES, Realm, SystemClock, TradeClient, TradeClock, TradeError,
    TradeTransport, league_choices,
};

/// Seconds between two fetches of the currency rates. The exchange has one rate an hour.
const RATES_AGE: i64 = 61 * 60;

/// Seconds after a failed fetch of the leagues before the next dialog fetches them again, so that
/// a site that refuses requests does not get one for each dialog.
const LEAGUES_RETRY: i64 = 30;

/// Seconds after which a dialog or a price check fetches the leagues again. The app can run for
/// days, and a new league can start in that time.
const LEAGUES_AGE: i64 = 60 * 60;

/// A value that the app fetches from the trade site.
#[derive(Debug, Clone)]
enum Fetch<T> {
    /// The new value loads. It has the value from before, if there is one.
    Loading(Option<T>),
    Ready(T),
    Failed(String),
}

/// The leagues of a realm for a drop-down.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LeagueChoices {
    /// The leagues, in the order of the drop-down.
    pub(crate) leagues: Vec<String>,
    /// Whether the list still loads.
    pub(crate) loading: bool,
    /// Why the list did not load. The drop-down has the permanent leagues then.
    pub(crate) error: Option<String>,
}

/// The trade site state of the app.
pub(crate) struct TradeSite {
    transport: Arc<dyn TradeTransport>,
    clock: Arc<dyn TradeClock>,
    clients: HashMap<Game, TradeClient>,
    /// The leagues of each realm, with the time of the fetch.
    leagues: HashMap<Realm, (i64, Fetch<Vec<String>>)>,
    rates: HashMap<Realm, (i64, Fetch<Arc<CurrencyRates>>)>,
    realms: HashMap<Game, Realm>,
    chosen_leagues: HashMap<Realm, String>,
    status: TradeStatus,
}

impl Global for TradeSite {}

impl TradeSite {
    /// Makes `transport` the way of the app to the trade site.
    pub(crate) fn install(transport: Arc<dyn TradeTransport>, cx: &mut App) {
        cx.set_global(Self::new(transport, Arc::new(SystemClock)));
    }

    /// The trade site through `transport`, which waits with `clock`.
    pub(crate) fn new(transport: Arc<dyn TradeTransport>, clock: Arc<dyn TradeClock>) -> Self {
        Self {
            transport,
            clock,
            clients: HashMap::new(),
            leagues: HashMap::new(),
            rates: HashMap::new(),
            realms: HashMap::new(),
            chosen_leagues: HashMap::new(),
            status: TradeStatus::default(),
        }
    }

    /// The client of `game`, or `None` when the app has no way to the trade site.
    pub(crate) fn client(game: Game, cx: &mut App) -> Option<TradeClient> {
        let site = cx.try_global::<Self>()?;
        if let Some(client) = site.clients.get(&game) {
            return Some(client.clone());
        }
        let client = TradeClient::new(game, site.transport.clone(), site.clock.clone());
        cx.global_mut::<Self>().clients.insert(game, client.clone());
        Some(client)
    }

    /// The realm that the user chose last for `game`.
    pub(crate) fn realm(game: Game, cx: &App) -> Realm {
        cx.try_global::<Self>()
            .and_then(|site| site.realms.get(&game).copied())
            .unwrap_or(Realm::of_game(game)[0])
    }

    pub(crate) fn set_realm(realm: Realm, cx: &mut App) {
        if cx.has_global::<Self>() {
            cx.global_mut::<Self>().realms.insert(realm.game(), realm);
        }
    }

    /// The league of `realm` that the user chose last, else the first of the list.
    pub(crate) fn league(realm: Realm, cx: &mut App) -> String {
        let choices = Self::leagues(realm, cx);
        let chosen = cx
            .try_global::<Self>()
            .and_then(|site| site.chosen_leagues.get(&realm).cloned());
        chosen
            .filter(|league| choices.leagues.contains(league))
            .or_else(|| choices.leagues.first().cloned())
            .unwrap_or_else(|| FALLBACK_LEAGUES[0].to_owned())
    }

    pub(crate) fn set_league(realm: Realm, league: String, cx: &mut App) {
        if cx.has_global::<Self>() {
            cx.global_mut::<Self>().chosen_leagues.insert(realm, league);
        }
    }

    /// The listing status that the user chose last.
    pub(crate) fn status(cx: &App) -> TradeStatus {
        cx.try_global::<Self>()
            .map_or_else(TradeStatus::default, |site| site.status)
    }

    pub(crate) fn set_status(status: TradeStatus, cx: &mut App) {
        if cx.has_global::<Self>() {
            cx.global_mut::<Self>().status = status;
        }
    }

    /// The leagues of `realm`. The first call fetches them.
    pub(crate) fn leagues(realm: Realm, cx: &mut App) -> LeagueChoices {
        let fallback = || FALLBACK_LEAGUES.map(str::to_owned).to_vec();
        let state = cx
            .try_global::<Self>()
            .and_then(|site| site.leagues.get(&realm))
            .map(|(_, state)| state.clone());
        match state {
            Some(Fetch::Ready(leagues)) => LeagueChoices {
                leagues,
                loading: false,
                error: None,
            },
            Some(Fetch::Failed(error)) => LeagueChoices {
                leagues: fallback(),
                loading: false,
                error: Some(error),
            },
            Some(Fetch::Loading(known)) => LeagueChoices {
                leagues: known.unwrap_or_else(fallback),
                loading: true,
                error: None,
            },
            None => {
                let loading = Self::fetch_leagues(realm, cx);
                LeagueChoices {
                    leagues: fallback(),
                    loading,
                    error: None,
                }
            }
        }
    }

    /// Fetches the leagues of `realm` again if the last fetch failed at least [`LEAGUES_RETRY`]
    /// seconds ago, or if the list is older than [`LEAGUES_AGE`]. A trade dialog calls it when it
    /// opens.
    pub(crate) fn refresh_leagues(realm: Realm, cx: &mut App) {
        let Some(site) = cx.try_global::<Self>() else {
            return;
        };
        let now = site.clock.now();
        let is_old = match site.leagues.get(&realm) {
            Some((fetched, Fetch::Failed(_))) => now - fetched >= LEAGUES_RETRY,
            Some((fetched, Fetch::Ready(_))) => now - fetched >= LEAGUES_AGE,
            Some((_, Fetch::Loading(_))) | None => false,
        };
        if is_old {
            Self::fetch_leagues(realm, cx);
        }
    }

    /// Fetches the leagues of `realm` again at once if the last fetch failed, because the user
    /// asks for it.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub(crate) fn retry_leagues(realm: Realm, cx: &mut App) {
        let failed = cx
            .try_global::<Self>()
            .and_then(|site| site.leagues.get(&realm))
            .is_some_and(|(_, state)| matches!(state, Fetch::Failed(_)));
        if failed {
            Self::fetch_leagues(realm, cx);
        }
    }

    /// Starts the fetch of the leagues of `realm`. `false` when the app has no trade site.
    fn fetch_leagues(realm: Realm, cx: &mut App) -> bool {
        let Some(client) = Self::client(realm.game(), cx) else {
            return false;
        };
        let site = cx.global_mut::<Self>();
        let now = site.clock.now();
        let known = match site.leagues.remove(&realm) {
            Some((_, Fetch::Ready(leagues) | Fetch::Loading(Some(leagues)))) => Some(leagues),
            _ => None,
        };
        site.leagues
            .insert(realm, (now, Fetch::Loading(known.clone())));
        let fetched = cx
            .background_executor()
            .spawn(async move { client.leagues(realm, &CancelToken::new()) });
        Self::store(fetched, cx, move |site, result| {
            let error = match result {
                Ok(leagues) if !leagues.is_empty() => {
                    let leagues = Fetch::Ready(league_choices(&leagues));
                    site.leagues.insert(realm, (now, leagues));
                    return;
                }
                Ok(_) => "the trade site returned no leagues".to_owned(),
                Err(error) => error.to_string(),
            };
            let state = known.map_or((now, Fetch::Failed(error)), |known| {
                // The list from before is better than none. The next dialog tries again soon.
                (now - LEAGUES_AGE + LEAGUES_RETRY, Fetch::Ready(known))
            });
            site.leagues.insert(realm, state);
        });
        true
    }

    /// The currency rates of `realm`, which the app fetches once an hour. `names` has the name of
    /// each currency base type of the game.
    pub(crate) fn rates(
        realm: Realm,
        names: &BTreeMap<String, String>,
        cx: &mut App,
    ) -> Option<Arc<CurrencyRates>> {
        let site = cx.try_global::<Self>()?;
        let now = site.clock.now();
        match site.rates.get(&realm) {
            Some((_, Fetch::Loading(_))) => return None,
            Some((fetched, Fetch::Ready(rates))) if now - fetched < RATES_AGE => {
                return Some(rates.clone());
            }
            Some((fetched, Fetch::Failed(_))) if now - fetched < RATES_AGE => return None,
            _ => {}
        }
        let client = Self::client(realm.game(), cx)?;
        let known = match cx.global::<Self>().rates.get(&realm) {
            Some((_, Fetch::Ready(rates))) => Some(rates.clone()),
            _ => None,
        };
        cx.global_mut::<Self>()
            .rates
            .insert(realm, (now, Fetch::Loading(None)));
        let names = names.clone();
        let fetched = cx
            .background_executor()
            .spawn(async move { client.currency_rates(realm, &names, &CancelToken::new()) });
        Self::store(fetched, cx, move |site, result| {
            let state = match result {
                Ok(rates) => Fetch::Ready(Arc::new(rates)),
                Err(error) => Fetch::Failed(error.to_string()),
            };
            site.rates.insert(realm, (now, state));
        });
        known
    }

    /// Gives the result of `fetched` to `store` when it comes.
    fn store<T: 'static>(
        fetched: Task<Result<T, TradeError>>,
        cx: &mut App,
        store: impl FnOnce(&mut Self, Result<T, TradeError>) + 'static,
    ) {
        cx.spawn(async move |cx| {
            let result = fetched.await;
            cx.update_global::<Self, _>(|site, _| store(site, result));
        })
        .detach();
    }
}
