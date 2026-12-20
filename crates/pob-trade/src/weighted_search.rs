//! Searches that fetch their listings (`TradeQueryRequests:SearchWithQuery`,
//! `SearchWithQueryWeightAdjusted`, and `SearchWithURL`).

use pob_core::Game;
use serde_json::{Value, json};

use crate::client::search_body;
use crate::urls::{Realm, parse_search_url};
use crate::{SearchResult, TradeClient, TradeError, TradeListing, TradeWatch};

/// The most items that the site returns for one search.
const SEARCH_CAP: u64 = 10_000;
/// The most searches of one weight-adjusted search. One search moves by at most 10 000 items.
const MAX_SEARCHES: u32 = 5;
/// Listings that the first fetch of a capped search reads to raise the minimum weight.
const FIRST_FETCH: usize = 10;

/// The listings of a search, and the API body of the last search.
#[derive(Debug, Clone, PartialEq)]
pub struct TradeSearchOutcome {
    /// The listings, best first.
    pub listings: Vec<TradeListing>,
    /// The API body of the last search. A weight-adjusted search changes its minimum weight.
    pub body: Value,
    /// ID of the last search, for its page on the trade site.
    pub search_id: String,
}

/// The best mods of the weighted group that a search without a login looks for.
const COUNT_FILTERS: usize = 15;
/// How many of those mods each item of a search without a login has.
const COUNT_MIN: u32 = 2;

/// The API body of the search that a player without a login can run in place of the weighted
/// search `query`: the site allows weighted searches only after a login, but it allows a search
/// of items with 2 of the 15 best mods, sorted by the value of the best mod. `None` when the
/// query has no weighted group.
#[must_use]
pub fn count_search_body(game: Game, query: &Value) -> Option<Value> {
    let mut query = query.clone();
    let group = query.pointer_mut("/stats/0")?;
    if group.get("type").and_then(Value::as_str) != Some("weight") {
        return None;
    }
    let ids: Vec<Value> = group
        .get("filters")?
        .as_array()?
        .iter()
        .filter_map(|filter| filter.get("id").cloned())
        .take(COUNT_FILTERS)
        .collect();
    let first = ids.first()?.as_str()?.to_owned();
    let min = COUNT_MIN.min(u32::try_from(ids.len()).unwrap_or(COUNT_MIN));
    let filters: Vec<Value> = ids.into_iter().map(|id| json!({ "id": id })).collect();
    *group = json!({ "type": "count", "value": { "min": min }, "filters": filters });
    Some(search_body(
        game,
        &query,
        &json!({ format!("stat.{first}"): "desc" }),
    ))
}

/// The minimum of the first stat group of an API body.
fn min_weight(body: &Value) -> f64 {
    body.pointer("/query/stats/0/value/min")
        .and_then(Value::as_f64)
        .unwrap_or(0.0)
}

fn set_min_weight(body: &mut Value, min: f64) {
    if let Some(group) = body.pointer_mut("/query/stats/0")
        && let Some(group) = group.as_object_mut()
    {
        let value = group.entry("value").or_insert_with(|| json!({}));
        if !value.is_object() {
            *value = json!({});
        }
        value["min"] = json!(min);
    }
}

/// The API body of a weighted search `query`: it sorts the listings by their weighted sum. The
/// query is the `query` member of the search, such as a query that `pob_build::trade` makes.
#[must_use]
pub fn weighted_search_body(game: Game, query: &Value) -> Value {
    search_body(game, query, &json!({ "statgroup.0": "desc" }))
}

impl TradeClient {
    /// Searches with the API body `body` and fetches its first `max_items` listings
    /// (`SearchWithQuery`).
    ///
    /// # Errors
    ///
    /// Returns [`TradeError::NoResults`] if the search finds nothing, or the error of a request.
    pub fn search_and_fetch(
        &self,
        realm: Realm,
        league: &str,
        body: Value,
        max_items: usize,
        watch: TradeWatch<'_>,
    ) -> Result<TradeSearchOutcome, TradeError> {
        let search = self.search(realm, league, &body, watch)?;
        if search.result.is_empty() {
            return Err(TradeError::NoResults);
        }
        Ok(TradeSearchOutcome {
            listings: self.fetch(&search.result, &search.id, max_items, watch)?,
            body,
            search_id: search.id,
        })
    }

    /// Searches with the weighted API body `body`, and changes the minimum weight of its first
    /// stat group until the search has between `max_items` and 10 000 items
    /// (`SearchWithQueryWeightAdjusted`). Then it fetches the best `max_items` listings. Too few
    /// items halve the minimum; a capped search moves it halfway to its best listing.
    ///
    /// # Errors
    ///
    /// Returns [`TradeError::NoResults`] if the last search finds nothing, or the error of a
    /// request.
    pub fn search_weight_adjusted(
        &self,
        realm: Realm,
        league: &str,
        mut body: Value,
        max_items: usize,
        watch: TradeWatch<'_>,
    ) -> Result<TradeSearchOutcome, TradeError> {
        let wanted = u64::try_from(max_items).unwrap_or(u64::MAX);
        // The previous search that the site capped, and its best listings.
        let mut capped: Option<(SearchResult, Vec<TradeListing>)> = None;
        for searches in 1..=MAX_SEARCHES {
            let search = self.search(realm, league, &body, watch)?;
            let last = searches == MAX_SEARCHES;
            if search.result.is_empty() && last {
                return Err(TradeError::NoResults);
            }
            // PoE 2 also adjusts a search with exactly `max_items` items.
            let enough = match self.game() {
                Game::Poe1 => search.total >= wanted,
                Game::Poe2 => search.total > wanted,
            };
            let done = enough && search.total < SEARCH_CAP;
            if !done && !last {
                if let Some(best) = self.adjust_min_weight(&mut body, &search, wanted, watch)? {
                    capped = Some((search, best));
                }
                continue;
            }
            let mut listings = self.fetch(&search.result, &search.id, max_items, watch)?;
            if let Some((previous, best)) = capped.filter(|_| search.total < wanted) {
                self.fill_from(&mut listings, &previous, best, max_items, watch)?;
            }
            return Ok(TradeSearchOutcome {
                listings,
                body,
                search_id: search.id,
            });
        }
        Err(TradeError::NoResults)
    }

    /// Halves the minimum weight of `body` after a search with too few items. After a capped
    /// search, it moves the minimum halfway to the weight of the best listing, and returns the
    /// best listings.
    fn adjust_min_weight(
        &self,
        body: &mut Value,
        search: &SearchResult,
        wanted: u64,
        watch: TradeWatch<'_>,
    ) -> Result<Option<Vec<TradeListing>>, TradeError> {
        let min = min_weight(body);
        if search.total < wanted {
            set_min_weight(body, min / 2.0);
            return Ok(None);
        }
        let first = &search.result[..search.result.len().min(FIRST_FETCH)];
        let best = self.fetch(first, &search.id, FIRST_FETCH, watch)?;
        let highest = best.first().map_or(0.0, |listing| listing.weight);
        set_min_weight(body, f64::midpoint(highest, min));
        Ok(Some(best))
    }

    /// Fills `listings` up to `max_items` with the best listings of the previous capped search:
    /// first the fetched ones, then the next IDs of that search.
    fn fill_from(
        &self,
        listings: &mut Vec<TradeListing>,
        previous: &SearchResult,
        best: Vec<TradeListing>,
        max_items: usize,
        watch: TradeWatch<'_>,
    ) -> Result<(), TradeError> {
        let mut ids: Vec<String> = Vec::new();
        for listing in listings.iter() {
            if !ids.contains(&listing.id) {
                ids.push(listing.id.clone());
            }
        }
        for listing in best {
            if listings.len() >= max_items {
                break;
            }
            if !ids.contains(&listing.id) {
                ids.push(listing.id.clone());
                listings.push(listing);
            }
        }
        let missing = max_items.saturating_sub(listings.len());
        if missing > 0 {
            let unfetched: Vec<String> = previous
                .result
                .iter()
                .filter(|id| !ids.contains(id))
                .take(missing)
                .cloned()
                .collect();
            listings.extend(self.fetch(&unfetched, &previous.id, max_items, watch)?);
        }
        Ok(())
    }

    /// Searches with the search of a search address of the trade site, and fetches its first
    /// `max_items` listings (`SearchWithURL`). A weighted search sorts by its weight, and it
    /// keeps its minimum: only searches of the app change their weights.
    ///
    /// # Errors
    ///
    /// Returns [`TradeError::InvalidUrl`] or [`TradeError::MalformedUrl`] for an address that is
    /// not a search, [`TradeError::NoResults`] if the search finds nothing, or the error of a
    /// request.
    pub fn search_url(
        &self,
        url: &str,
        max_items: usize,
        watch: TradeWatch<'_>,
    ) -> Result<(Realm, String, TradeSearchOutcome), TradeError> {
        let (realm, league, json) = parse_search_url(self.game(), url)?;
        let mut query: Value = serde_json::from_str(&json).map_err(|_| TradeError::MalformedUrl)?;
        let groups = query
            .get_mut("stats")
            .and_then(Value::as_array_mut)
            .filter(|groups| !groups.is_empty())
            .ok_or(TradeError::MalformedUrl)?;
        if !groups
            .iter()
            .all(|group| group.get("type").is_some_and(Value::is_string))
        {
            return Err(TradeError::MalformedUrl);
        }
        let weighted = groups
            .iter()
            .position(|group| group.get("type").and_then(Value::as_str) == Some("weight"));
        let sort = if let Some(index) = weighted {
            // The site sorts by the first stat group.
            groups.swap(0, index);
            json!({ "statgroup.0": "desc" })
        } else {
            json!({ "price": "asc" })
        };
        let body = search_body(self.game(), &query, &sort);
        let outcome = self.search_and_fetch(realm, &league, body, max_items, watch)?;
        Ok((realm, league, outcome))
    }
}

#[cfg(test)]
mod tests;
