use std::sync::Mutex;

use serde_json::json;

use super::*;
use crate::test_support::{Waits, answer, fake_client, fetch_answer, item_ids, watch};
use crate::{TradeAnswer, TradeRequest};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn weighted_body(min: f64) -> Value {
    json!({
        "query": { "stats": [{ "type": "weight", "value": { "min": min }, "filters": [] }] },
        "sort": { "statgroup.0": "desc" },
        "engine": "new",
    })
}

/// A site whose searches answer with `searches` in order, and whose fetches answer with the
/// listings of the IDs.
fn site_of(
    searches: Vec<(u64, Vec<String>)>,
) -> impl Fn(&TradeRequest) -> Result<TradeAnswer, TradeError> + Send + Sync {
    let searches = Mutex::new(searches.into_iter());
    move |request| {
        if request.url.contains("/fetch/") {
            return Ok(fetch_answer(request));
        }
        let next = searches
            .lock()
            .ok()
            .and_then(|mut searches| searches.next());
        let (total, ids) = next.ok_or(TradeError::BadAnswer)?;
        Ok(answer(
            200,
            &json!({ "id": format!("search{total}"), "total": total, "result": ids }),
            &[],
        ))
    }
}

fn min_weights(bodies: &[Value]) -> Vec<f64> {
    bodies.iter().map(min_weight).collect()
}

#[test]
fn stops_after_five_searches() -> TestResult {
    let capped = (10_000, vec!["item1".to_owned()]);
    let searches = vec![
        capped.clone(),
        capped.clone(),
        capped.clone(),
        capped,
        (11, item_ids(1, 11)),
    ];
    let (client, site) = fake_client(Game::Poe1, site_of(searches));
    let waits = Waits::new();
    let outcome = client.search_weight_adjusted(
        Realm::Pc,
        "Standard",
        weighted_body(0.0),
        10,
        watch!(waits),
    )?;
    assert_eq!(site.bodies().len(), 5);
    assert_eq!(outcome.listings.len(), 10);
    assert_eq!(outcome.search_id, "search11");
    Ok(())
}

#[test]
fn halves_the_minimum_weight_while_the_search_finds_too_few_items() -> TestResult {
    let searches = vec![(0, Vec::new()), (3, item_ids(1, 3)), (20, item_ids(1, 20))];
    let (client, site) = fake_client(Game::Poe1, site_of(searches));
    let waits = Waits::new();
    let outcome = client.search_weight_adjusted(
        Realm::Pc,
        "Standard",
        weighted_body(100.0),
        10,
        watch!(waits),
    )?;
    assert_eq!(min_weights(&site.bodies()), [100.0, 50.0, 25.0]);
    assert_eq!(min_weight(&outcome.body), 25.0);
    assert_eq!(outcome.listings.len(), 10);
    Ok(())
}

#[test]
fn raises_a_capped_minimum_and_fills_from_the_capped_search() -> TestResult {
    // The capped search has listings item90 to item60. Its best listing weighs 90.
    let capped: Vec<String> = (60..=90)
        .rev()
        .map(|number| format!("item{number}"))
        .collect();
    let few = (2, item_ids(88, 89));
    let searches = vec![(10_000, capped), few.clone(), few.clone(), few.clone(), few];
    let (client, site) = fake_client(Game::Poe1, site_of(searches));
    let waits = Waits::new();
    let outcome = client.search_weight_adjusted(
        Realm::Pc,
        "Standard",
        weighted_body(10.0),
        15,
        watch!(waits),
    )?;
    // Halfway to the best weight 90, then halves until the last search.
    assert_eq!(min_weights(&site.bodies()), [10.0, 50.0, 25.0, 12.5, 6.25]);
    let ids: Vec<&str> = outcome
        .listings
        .iter()
        .map(|listing| listing.id.as_str())
        .collect();
    // The last search, then the fetched best of the capped search, then its next IDs.
    let mut expected = vec!["item88", "item89", "item90"];
    expected.extend([
        "item87", "item86", "item85", "item84", "item83", "item82", "item81",
    ]);
    expected.extend(["item80", "item79", "item78", "item77", "item76"]);
    assert_eq!(ids, expected);
    let urls = site.urls();
    assert!(urls[1].contains("item90,item89"), "{}", urls[1]);
    assert!(
        urls.last().is_some_and(
            |url| url.ends_with("item80,item79,item78,item77,item76?query=search10000")
        )
    );
    Ok(())
}

#[test]
fn poe2_adjusts_a_search_with_exactly_the_wanted_items() -> TestResult {
    let searches = vec![(10, item_ids(1, 10)), (12, item_ids(1, 12))];
    let (client, site) = fake_client(Game::Poe2, site_of(searches.clone()));
    let waits = Waits::new();
    let body = json!({ "query": { "stats": [{ "type": "weight", "value": { "min": 4 } }] } });
    client.search_weight_adjusted(Realm::Poe2, "Standard", body.clone(), 10, watch!(waits))?;
    // Halfway to the weight 1 of the best listing.
    assert_eq!(min_weights(&site.bodies()), [4.0, 2.5]);
    let (client, site) = fake_client(Game::Poe1, site_of(searches));
    client.search_weight_adjusted(Realm::Pc, "Standard", body, 10, watch!(waits))?;
    assert_eq!(site.bodies().len(), 1);
    Ok(())
}

#[test]
fn reports_a_search_without_items_after_the_last_try() {
    let searches = vec![(0, Vec::new()); 5];
    let (client, site) = fake_client(Game::Poe1, site_of(searches));
    let waits = Waits::new();
    let result =
        client.search_weight_adjusted(Realm::Pc, "Standard", weighted_body(8.0), 10, watch!(waits));
    assert_eq!(result, Err(TradeError::NoResults));
    assert_eq!(min_weights(&site.bodies()), [8.0, 4.0, 2.0, 1.0, 0.5]);
}

fn search_url(query: &Value) -> String {
    crate::query_page_url(Realm::Pc, "Standard", query)
}

#[test]
fn searches_a_pasted_search_by_price_and_returns_its_body() -> TestResult {
    let query = json!({ "stats": [{ "type": "and", "filters": [{ "id": "explicit.stat_3299347043", "value": { "min": 1 } }] }] });
    let (client, site) = fake_client(Game::Poe1, site_of(vec![(1, item_ids(1, 1))]));
    let waits = Waits::new();
    let (realm, league, outcome) = client.search_url(&search_url(&query), 10, watch!(waits))?;
    assert_eq!((realm, league.as_str()), (Realm::Pc, "Standard"));
    let expected = json!({ "query": query, "sort": { "price": "asc" }, "engine": "new" });
    assert_eq!(outcome.body, expected);
    assert_eq!(site.bodies(), [expected]);
    assert_eq!(outcome.listings.len(), 1);
    Ok(())
}

#[test]
fn moves_the_weighted_group_of_a_pasted_search_first_and_keeps_its_minimum() -> TestResult {
    let query = json!({ "stats": [
        { "type": "count", "value": { "min": 1 }, "filters": [] },
        { "type": "weight", "value": { "min": 2000 }, "filters": [] },
    ] });
    let (client, site) = fake_client(Game::Poe2, site_of(vec![(5, item_ids(1, 5))]));
    let waits = Waits::new();
    let url = crate::query_page_url(Realm::Poe2, "Standard", &query);
    let (_, _, outcome) = client.search_url(&url, 10, watch!(waits))?;
    let body = &site.bodies()[0];
    assert_eq!(body["sort"], json!({ "statgroup.0": "desc" }));
    assert_eq!(body["query"]["stats"][0]["type"], "weight");
    assert_eq!(body["query"]["stats"][1]["type"], "count");
    assert_eq!(body.get("engine"), None);
    assert_eq!(min_weight(&outcome.body), 2000.0);
    assert_eq!(site.bodies().len(), 1);
    Ok(())
}

#[test]
fn reports_no_items_of_a_pasted_search_without_relaxing_it() {
    let query = json!({ "stats": [{ "type": "weight", "value": { "min": 2000 }, "filters": [] }] });
    let (client, site) = fake_client(Game::Poe1, site_of(vec![(0, Vec::new())]));
    let waits = Waits::new();
    let result = client.search_url(&search_url(&query), 10, watch!(waits));
    assert_eq!(result, Err(TradeError::NoResults));
    assert_eq!(site.bodies().len(), 1);
}

#[test]
fn rejects_malformed_pasted_searches() {
    for query in [
        json!({ "stats": [] }),
        json!({ "stats": [{ "type": "and" }, false] }),
        json!({ "stats": [{}] }),
        json!(42),
    ] {
        let (client, site) = fake_client(Game::Poe1, site_of(Vec::new()));
        let waits = Waits::new();
        let result = client.search_url(&search_url(&query), 10, watch!(waits));
        assert_eq!(result, Err(TradeError::MalformedUrl), "{query}");
        assert_eq!(site.requests().len(), 0);
    }
    let (client, _) = fake_client(Game::Poe1, site_of(Vec::new()));
    let waits = Waits::new();
    let result = client.search_url("https://example.com/", 10, watch!(waits));
    assert_eq!(result, Err(TradeError::InvalidUrl));
}

#[test]
fn weighted_bodies_sort_by_the_weighted_sum() {
    let query = json!({ "stats": [] });
    assert_eq!(
        weighted_search_body(Game::Poe1, &query),
        json!({ "query": query, "sort": { "statgroup.0": "desc" }, "engine": "new" })
    );
    assert_eq!(
        weighted_search_body(Game::Poe2, &query),
        json!({ "query": query, "sort": { "statgroup.0": "desc" } })
    );
}

#[test]
fn a_search_without_login_counts_the_best_weighted_mods() -> Result<(), &'static str> {
    let filters: Vec<Value> = (0..20)
        .map(|index| json!({ "id": format!("explicit.stat_{index}"), "value": { "weight": 1 } }))
        .collect();
    let query = json!({
        "status": { "option": "securable" },
        "stats": [
            { "type": "weight", "value": { "min": 10 }, "filters": filters },
            { "type": "and", "filters": [] },
        ],
    });
    let body = count_search_body(Game::Poe1, &query).ok_or("no body")?;
    let group = &body["query"]["stats"][0];
    assert_eq!(group["type"], "count");
    assert_eq!(group["value"], json!({ "min": 2 }));
    assert_eq!(group["filters"].as_array().map(Vec::len), Some(15));
    assert_eq!(group["filters"][0], json!({ "id": "explicit.stat_0" }));
    assert_eq!(body["query"]["stats"][1]["type"], "and");
    assert_eq!(body["sort"], json!({ "stat.explicit.stat_0": "desc" }));
    assert_eq!(body["engine"], "new");
    let plain = json!({ "stats": [{ "type": "and", "filters": [] }] });
    assert_eq!(count_search_body(Game::Poe1, &plain), None);
    Ok(())
}
