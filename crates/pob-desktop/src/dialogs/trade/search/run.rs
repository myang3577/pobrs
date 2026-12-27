//! "Find best" of a row: the weights of the mods, the search of the trade site, and the rating
//! of the listings (`TradeQuery:PriceItemRowDisplay` "Find best" and `UpdateControlsWithItems`).

use gpui::{AsyncApp, Context, WeakEntity};
use pob_build::CancelToken;
use pob_build::trade::{TradeListingRating, TradeQuery};
use pob_trade::{
    Realm, TradeError, TradeListing, TradeSearchOutcome, TradeWatch, count_search_body,
    query_page_url, search_page_url, weighted_search_body,
};

use super::{Results, Stage, TradeResults, TradeSearchDialog, has_site};
use crate::dialogs::trade::site::TradeSite;
use crate::dialogs::trade::site_controls::SiteControls;
use crate::session::CancelableTask;

/// The most listings that a search fetches: two pages, the default of upstream.
const MAX_LISTINGS: usize = 20;

/// The note of the results of the search without a login.
pub(super) const COUNT_NOTE: &str = "The trade site only sorts by weight when you're signed in, \
                                     so these results may miss some upgrades. Click Open search \
                                     to see the full list there.";

/// Why a search found nothing to show.
enum Failure {
    /// The search cannot run, with the message for the user.
    Message(String),
    /// The site has no such item.
    NoResults,
    /// The site asks for a login for the search. The user can open it on the site.
    Login,
}

impl From<TradeError> for Failure {
    fn from(error: TradeError) -> Self {
        match error {
            TradeError::LoginRequired => Self::Login,
            TradeError::NoResults => Self::NoResults,
            error => Self::Message(capitalized(&error.to_string())),
        }
    }
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect::<String>() + "."
    })
}

impl TradeSearchDialog {
    /// Starts "Find best" of row `index`. A running search of the row stops.
    pub(super) fn find_best(&mut self, index: usize, cx: &mut Context<Self>) {
        if !has_site(cx) {
            self.rows[index].notice = Some("Unable to connect to the trade site.".to_owned());
            cx.notify();
            return;
        }
        let realm = self.site.read(cx).realm(cx);
        let league = SiteControls::league_of(&self.site, cx);
        let mut options = self.controls.options(cx);
        options.status = SiteControls::status(cx);
        let Some(client) = TradeSite::client(self.game, cx) else {
            return;
        };
        let state = &mut self.rows[index];
        state.results = None;
        state.page = None;
        state.notice = None;
        state.stage = Stage::Weighing;
        let target = state.row.target.clone();
        let cancel = CancelToken::new();
        let token = cancel.clone();
        let session = self.session.clone();
        let task = cx.spawn(async move |this, cx| {
            let weights = options.stat_weights.clone();
            let result_mods = options.result_mods;
            let weighing = {
                let (target, token) = (target.clone(), token.clone());
                session.read_with(cx, |session, cx| {
                    session.query(
                        move |session| session.trade_query(target, options, &token),
                        cx,
                    )
                })
            };
            let query = match weighing.await {
                Ok(query) => query,
                Err(error) => {
                    let failure = Failure::Message(capitalized(&error.to_string()));
                    Self::finish(&this, index, Err((failure, None)), cx);
                    return;
                }
            };
            let page = query_page_url(realm, &league, &query.query);
            let _ = this.update(cx, |this, cx| {
                this.rows[index].stage = Stage::Searching;
                this.rows[index].page = Some(page.clone());
                cx.notify();
            });
            let outcome =
                Self::search(&this, index, (client, realm, &league), &query, &token, cx).await;
            let (outcome, counted) = match outcome {
                Ok(outcome) => outcome,
                Err(error) => {
                    Self::finish(&this, index, Err((Failure::from(error), Some(page))), cx);
                    return;
                }
            };
            // The page of a search without a login stays the weighted search.
            let page = if counted {
                page
            } else {
                search_page_url(realm, &league, &outcome.search_id)
            };
            let _ = this.update(cx, |this, cx| {
                this.rows[index].stage = Stage::Rating;
                this.rows[index].page = Some(page.clone());
                cx.notify();
            });
            let texts: Vec<String> = outcome
                .listings
                .iter()
                .map(|listing| listing.item_text.clone())
                .collect();
            let rating = session.read_with(cx, |session, cx| {
                session.query(
                    move |session| {
                        session.rate_trade_listings(target, weights, result_mods, texts, &token)
                    },
                    cx,
                )
            });
            let result = match rating.await {
                Ok(ratings) => {
                    let mut results = rated(outcome, ratings, realm, league);
                    results.note = counted.then_some(COUNT_NOTE);
                    Ok(results)
                }
                Err(error) => Err((
                    Failure::Message(capitalized(&error.to_string())),
                    Some(page),
                )),
            };
            Self::finish(&this, index, result, cx);
        });
        self.rows[index].task = Some(CancelableTask::new(cancel, task));
        self.focused = Some(index);
        cx.notify();
    }

    /// Searches the trade site, and shows the waits for the rate limits in the row. When the
    /// weighted search needs a login, it searches the items with the best mods, and the result
    /// says so.
    async fn search(
        this: &WeakEntity<Self>,
        index: usize,
        (client, realm, league): (pob_trade::TradeClient, Realm, &str),
        query: &TradeQuery,
        token: &CancelToken,
        cx: &mut AsyncApp,
    ) -> Result<(TradeSearchOutcome, bool), TradeError> {
        let (waits, waited) = async_channel::unbounded::<i64>();
        let shown = this.clone();
        let notices = cx.spawn(async move |cx| {
            while let Ok(seconds) = waited.recv().await {
                let _ = shown.update(cx, |this, cx| {
                    this.rows[index].notice = (seconds > 0).then(|| {
                        format!("Rate-limited by the trade site; retrying in {seconds}s.")
                    });
                    cx.notify();
                });
            }
        });
        let body = weighted_search_body(client.game(), &query.query);
        let counted = count_search_body(client.game(), &query.query);
        let (league, token) = (league.to_owned(), token.clone());
        let outcome = cx
            .background_executor()
            .spawn(async move {
                let on_wait = move |seconds: i64| {
                    let _ = waits.try_send(seconds);
                };
                let watch = TradeWatch {
                    cancel: &token,
                    on_wait: &on_wait,
                };
                match client.search_weight_adjusted(realm, &league, body, MAX_LISTINGS, watch) {
                    Err(TradeError::LoginRequired) => {
                        let counted = counted.ok_or(TradeError::LoginRequired)?;
                        client
                            .search_and_fetch(realm, &league, counted, MAX_LISTINGS, watch)
                            .map(|outcome| (outcome, true))
                    }
                    outcome => outcome.map(|outcome| (outcome, false)),
                }
            })
            .await;
        drop(notices);
        let _ = this.update(cx, |this, cx| {
            this.rows[index].notice = None;
            cx.notify();
        });
        outcome
    }

    /// Shows the end of the search of row `index`.
    fn finish(
        this: &WeakEntity<Self>,
        index: usize,
        result: Result<Results, (Failure, Option<String>)>,
        cx: &mut AsyncApp,
    ) {
        let _ = this.update(cx, |this, cx| {
            let state = &mut this.rows[index];
            state.stage = Stage::Idle;
            state.task = None;
            // A search that found nothing replaces the results of the search before too.
            let items = match &result {
                Ok(results) => Some(results.items()),
                Err((Failure::NoResults, _)) => Some(Vec::new()),
                Err((Failure::Message(_) | Failure::Login, _)) => None,
            };
            if let Some(items) = items {
                cx.emit(TradeResults {
                    target: state.row.target.clone(),
                    items,
                });
            }
            match result {
                Ok(results) if results.rated.is_empty() => {
                    state.notice = Some("None of the returned items fit this slot.".to_owned());
                }
                Ok(results) => {
                    state.notice = results.note.map(str::to_owned);
                    state.results = Some(results);
                }
                Err((failure, page)) => {
                    if page.is_some() {
                        state.page = page;
                    }
                    state.notice = Some(match failure {
                        Failure::Message(message) => message,
                        Failure::NoResults => "No matching items found.".to_owned(),
                        Failure::Login => "This search requires signing in to the trade site. \
                                           Click Open search to view it in your browser."
                            .to_owned(),
                    });
                }
            }
            this.resort(cx);
        });
    }
}

/// The listings of `outcome` that fit, with their ratings.
fn rated(
    outcome: TradeSearchOutcome,
    ratings: Vec<Option<TradeListingRating>>,
    realm: Realm,
    league: String,
) -> Results {
    let rated: Vec<(TradeListing, TradeListingRating)> = outcome
        .listings
        .into_iter()
        .zip(ratings)
        .filter_map(|(listing, rating)| Some((listing, rating?)))
        .collect();
    Results {
        realm,
        league,
        body: outcome.body,
        order: (0..rated.len()).collect(),
        rated,
        chosen: None,
        note: None,
    }
}
