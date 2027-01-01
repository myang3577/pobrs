use serde_json::json;

use super::*;
use crate::test_support::{START, Waits, answer, fake_client, fetch_answer, item_ids, watch};

mod concurrency;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn search_answer(ids: &[String], total: u64) -> TradeAnswer {
    answer(
        200,
        &json!({ "id": "searchId", "total": total, "result": ids }),
        &[],
    )
}

/// A page that is not the API, such as a check for bots.
fn page(status: u16) -> TradeAnswer {
    TradeAnswer {
        status,
        headers: Vec::new(),
        body: "<!DOCTYPE html>".to_owned(),
    }
}

#[test]
fn searches_the_league_of_the_realm_with_the_body() -> TestResult {
    let (client, site) = fake_client(Game::Poe1, |_| Ok(search_answer(&item_ids(1, 2), 2)));
    let waits = Waits::new();
    let body = json!({ "query": { "stats": [] } });
    let result = client.search(Realm::Sony, "Hardcore Test", &body, watch!(waits))?;
    assert_eq!(result.id, "searchId");
    assert_eq!((result.total, result.result), (2, item_ids(1, 2)));
    assert_eq!(
        site.urls(),
        ["https://www.pathofexile.com/api/trade/search/sony/Hardcore%20Test"]
    );
    assert_eq!(site.bodies(), [body]);
    Ok(())
}

#[test]
fn poe2_searches_use_the_trade2_api() -> TestResult {
    let (client, site) = fake_client(Game::Poe2, |_| Ok(search_answer(&item_ids(1, 1), 1)));
    let waits = Waits::new();
    client.search(Realm::Poe2, "Standard", &json!({}), watch!(waits))?;
    assert_eq!(
        site.urls(),
        ["https://www.pathofexile.com/api/trade2/search/poe2/Standard"]
    );
    Ok(())
}

#[test]
fn reports_the_errors_of_the_site() {
    let cases = [
        (
            answer(
                400,
                &json!({ "error": { "code": 2, "message": "Invalid query" } }),
                &[],
            ),
            TradeError::Api {
                code: 2,
                message: "Invalid query".to_owned(),
            },
        ),
        (
            answer(
                400,
                &json!({ "error": { "code": 2, "message": "Query is too complex. Please reduce the amount of filters used.\nLogging in will increase this limit." } }),
                &[],
            ),
            TradeError::LoginRequired,
        ),
        (answer(503, &json!({}), &[]), TradeError::Status(503)),
        (answer(403, &json!({}), &[]), TradeError::Blocked),
        (page(200), TradeError::Blocked),
        (page(400), TradeError::Blocked),
    ];
    for (reply, expected) in cases {
        let (client, _) = fake_client(Game::Poe1, move |_| Ok(reply.clone()));
        let waits = Waits::new();
        let result = client.search(Realm::Pc, "Standard", &json!({}), watch!(waits));
        assert_eq!(result, Err(expected));
    }
}

#[test]
fn a_search_without_items_returns_no_ids() -> TestResult {
    let (client, _) = fake_client(Game::Poe1, |_| Ok(search_answer(&[], 0)));
    let waits = Waits::new();
    let result = client.search(Realm::Pc, "Standard", &json!({}), watch!(waits))?;
    assert_eq!(result.result, Vec::<String>::new());
    Ok(())
}

#[test]
fn waits_for_the_rate_limit_between_searches() -> TestResult {
    // One search each 10 seconds after the margin of one request.
    let limits = [
        ("X-Rate-Limit-Policy", "trade-search-request-limit"),
        ("X-Rate-Limit-Rules", "Ip"),
        ("X-Rate-Limit-Ip", "2:10:60"),
        ("X-Rate-Limit-Ip-State", "1:10:0"),
    ];
    let reply = answer(
        200,
        &json!({ "id": "a", "total": 1, "result": ["item1"] }),
        &limits,
    );
    let (client, site) = fake_client(Game::Poe1, move |_| Ok(reply.clone()));
    let waits = Waits::new();
    for _ in 0..3 {
        client.search(Realm::Pc, "Standard", &json!({}), watch!(waits))?;
    }
    let times: Vec<i64> = site
        .requests()
        .iter()
        .map(|(time, _)| time - START)
        .collect();
    assert_eq!(times, [0, 11, 22]);
    assert_eq!(waits.recorded().first(), Some(&11));
    Ok(())
}

#[test]
fn retries_a_rate_limited_request_with_a_growing_wait() -> TestResult {
    let count = std::sync::atomic::AtomicUsize::new(0);
    let (client, site) = fake_client(Game::Poe1, move |_| {
        let number = count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(match number {
            0 | 1 => answer(429, &json!({}), &[]),
            2 => answer(429, &json!({}), &[("Retry-After", "30")]),
            _ => search_answer(&item_ids(1, 1), 1),
        })
    });
    let waits = Waits::new();
    client.search(Realm::Pc, "Standard", &json!({}), watch!(waits))?;
    let times: Vec<i64> = site
        .requests()
        .iter()
        .map(|(time, _)| time - START)
        .collect();
    assert_eq!(times, [0, 2, 6, 36]);
    assert_eq!(waits.recorded().first(), Some(&2));
    let ends = waits.recorded().into_iter().filter(|&seconds| seconds == 0);
    assert_eq!(ends.count(), 3, "each wait ends");
    Ok(())
}

#[test]
fn a_canceled_search_sends_nothing() {
    let (client, site) = fake_client(Game::Poe1, |_| Ok(search_answer(&[], 0)));
    let waits = Waits::new();
    waits.cancel.cancel();
    let result = client.search(Realm::Pc, "Standard", &json!({}), watch!(waits));
    assert_eq!(result, Err(TradeError::Canceled));
    assert_eq!(site.requests().len(), 0);
}

#[test]
fn a_cancel_stops_a_wait() {
    let (client, site) = fake_client(Game::Poe1, |_| Ok(answer(429, &json!({}), &[])));
    let waits = Waits::new();
    let cancel = waits.cancel.clone();
    let watch = TradeWatch {
        cancel: &waits.cancel,
        on_wait: &|_| cancel.cancel(),
    };
    let result = client.search(Realm::Pc, "Standard", &json!({}), watch);
    assert_eq!(result, Err(TradeError::Canceled));
    assert_eq!(site.requests().len(), 1);
}

#[test]
fn fetches_at_most_the_wanted_listings_ten_at_a_time() -> TestResult {
    let (client, site) = fake_client(Game::Poe1, |request| Ok(fetch_answer(request)));
    let waits = Waits::new();
    let listings = client.fetch(&item_ids(1, 11), "queryId", 10, watch!(waits))?;
    assert_eq!(listings.len(), 10);
    assert_eq!(
        site.urls(),
        [format!(
            "https://www.pathofexile.com/api/trade/fetch/{}?query=queryId",
            item_ids(1, 10).join(",")
        )]
    );
    let listings = client.fetch(&item_ids(1, 25), "queryId", 20, watch!(waits))?;
    assert_eq!(listings.len(), 20);
    assert_eq!(site.urls().len(), 3);
    Ok(())
}

#[test]
fn a_blocked_fetch_is_not_a_bad_answer() {
    for (reply, expected) in [
        (page(200), TradeError::Blocked),
        (answer(403, &json!({}), &[]), TradeError::Blocked),
        (answer(200, &json!({}), &[]), TradeError::BadAnswer),
    ] {
        let (client, _) = fake_client(Game::Poe2, move |_| Ok(reply.clone()));
        let waits = Waits::new();
        let result = client.fetch(&item_ids(1, 1), "queryId", 10, watch!(waits));
        assert_eq!(result, Err(expected));
    }
}

#[test]
fn the_cheapest_search_sorts_by_price() {
    let query = json!({ "stats": [] });
    assert_eq!(
        cheapest_search_body(Game::Poe1, &query),
        json!({ "query": query, "sort": { "price": "asc" }, "engine": "new" })
    );
    assert_eq!(
        cheapest_search_body(Game::Poe2, &query),
        json!({ "query": query, "sort": { "price": "asc" } })
    );
}

#[test]
fn skips_fetched_listings_that_are_gone() -> TestResult {
    let (client, _) = fake_client(Game::Poe1, |request| {
        let mut reply = fetch_answer(request);
        let mut json: Value =
            serde_json::from_str(&reply.body).map_err(|_| TradeError::BadAnswer)?;
        json["result"][0] = Value::Null;
        reply.body = json.to_string();
        Ok(reply)
    });
    let waits = Waits::new();
    let listings = client.fetch(&item_ids(1, 3), "queryId", 10, watch!(waits))?;
    let ids: Vec<&str> = listings.iter().map(|listing| listing.id.as_str()).collect();
    assert_eq!(ids, ["item2", "item3"]);
    Ok(())
}

#[test]
fn lists_the_trade_leagues_of_a_realm() -> TestResult {
    let leagues = json!({ "result": [
        { "id": "Standard", "realm": "pc", "text": "Standard" },
        { "id": "Hardcore", "realm": "xbox", "text": "Hardcore" },
        { "id": "My League (PL1)", "realm": "pc", "text": "My League (PL1)" },
    ] });
    let (client, site) = fake_client(Game::Poe1, move |_| Ok(answer(200, &leagues, &[])));
    let found = client.leagues(Realm::Pc, &CancelToken::new())?;
    assert_eq!(found, ["Standard", "My League (PL1)"]);
    assert_eq!(
        site.urls(),
        ["https://www.pathofexile.com/api/trade/data/leagues"]
    );
    let (client, _) = fake_client(Game::Poe1, |_| {
        Ok(answer(
            200,
            &json!({ "error": { "code": 1, "message": "down" } }),
            &[],
        ))
    });
    let error = client.leagues(Realm::Pc, &CancelToken::new());
    assert_eq!(
        error,
        Err(TradeError::Api {
            code: 1,
            message: "down".to_owned()
        })
    );
    Ok(())
}
