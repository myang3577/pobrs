use pob_core::Game;
use serde_json::json;

use super::*;
use crate::test_support::{START, answer, fake_client};

const EXALT: &str = "Metadata/Items/Currency/CurrencyAddModToRare";
const ALCH: &str = "Metadata/Items/Currency/CurrencyUpgradeToRare";
const STACKED_DECK: &str = "Metadata/Items/DivinationCards/DivinationCardDeck";

fn currency_names() -> BTreeMap<String, String> {
    [
        (DIVINE, "Divine Orb"),
        (CHAOS, "Chaos Orb"),
        (EXALT, "Exalted Orb"),
        (ALCH, "Orb of Alchemy"),
        (STACKED_DECK, "Stacked Deck"),
    ]
    .into_iter()
    .map(|(id, name)| (id.to_owned(), name.to_owned()))
    .collect()
}

/// Static trade data: the short ID of each currency name.
fn static_data() -> Value {
    json!({ "result": [{ "entries": [
        { "id": "sep", "text": "" },
        { "id": "divine", "text": "Divine Orb" },
        { "id": "chaos", "text": "Chaos Orb" },
        { "id": "exalt", "text": "Exalted Orb" },
        { "id": "alch", "text": "Orb of Alchemy" },
        { "id": "stacked-deck", "text": "Stacked Deck" },
    ] }] })
}

fn market(from: &str, to: &str, ratios: (f64, f64), stock: f64) -> Value {
    json!({
        "league": "Standard",
        "market_pair": [from, to],
        "lowest_ratio": { from: ratios.0, to: ratios.1 },
        "highest_stock": { from: stock, to: stock },
    })
}

fn rates_of(markets: &[Value]) -> CurrencyRates {
    let names = currency_names();
    let static_data = static_data();
    parse_rates(
        &json!({ "markets": markets }),
        &short_ids(&static_data, &names),
    )
}

fn assert_rate(rates: &CurrencyRates, currency: &str, expected: f64) {
    let rate = rates.to_divines("Standard", currency, 1.0);
    assert!(
        rate.is_some_and(|rate| (rate - expected).abs() < 1e-12),
        "{currency}: {rate:?}"
    );
}

#[test]
fn converts_chained_markets_to_divine_values() {
    let rates = rates_of(&[
        market(EXALT, DIVINE, (10.0, 1.0), 100.0),
        market(CHAOS, DIVINE, (200.0, 1.0), 500.0),
        // An Orb of Alchemy is 0.2 Chaos Orbs, so 0.001 Divine Orbs.
        market(ALCH, CHAOS, (5.0, 1.0), 1000.0),
        market(STACKED_DECK, DIVINE, (50.0, 1.0), 1000.0),
    ]);
    assert_rate(&rates, "divine", 1.0);
    assert_rate(&rates, "exalt", 0.1);
    assert_rate(&rates, "chaos", 0.005);
    assert_rate(&rates, "alch", 0.001);
    assert_rate(&rates, "stacked-deck", 0.02);
    assert_eq!(rates.to_divines("Standard", "mirror", 1.0), None);
    assert_eq!(rates.to_divines("Hardcore", "chaos", 1.0), None);
}

#[test]
fn prices_a_divine_market_of_a_general_currency_in_the_other_currency() {
    // The pair lists the Divine Orb first.
    let rates = rates_of(&[market(DIVINE, EXALT, (1.0, 10.0), 100.0)]);
    assert_rate(&rates, "exalt", 0.1);
}

#[test]
fn keeps_the_market_with_the_most_stock() {
    let rates = rates_of(&[
        market(EXALT, DIVINE, (10.0, 1.0), 50.0),
        market(EXALT, DIVINE, (5.0, 1.0), 200.0),
    ]);
    assert_rate(&rates, "exalt", 0.2);
}

#[test]
fn a_league_without_usable_markets_has_no_rates() {
    let rates = rates_of(&[market(EXALT, DIVINE, (0.0, 1.0), 100.0)]);
    assert_eq!(rates.league("Standard"), None);
}

#[test]
fn fetches_the_exchange_of_the_hour_before_the_last_full_hour() -> Result<(), TradeError> {
    let (client, site) = fake_client(Game::Poe1, |request| {
        Ok(if request.url.ends_with("data/static") {
            answer(200, &static_data(), &[])
        } else {
            answer(
                200,
                &json!({ "markets": [market(EXALT, DIVINE, (10.0, 1.0), 1.0)] }),
                &[],
            )
        })
    });
    let rates = client.currency_rates(Realm::Xbox, &currency_names(), &CancelToken::new())?;
    assert_rate(&rates, "exalt", 0.1);
    let by_base_type = rates.by_base_type("Standard");
    assert_eq!(by_base_type.get(DIVINE), Some(&1.0));
    assert_eq!(
        by_base_type.get(EXALT),
        rates.league("Standard").and_then(|own| own.get("exalt"))
    );
    let hour = (START / HOUR - 1) * HOUR;
    assert_eq!(
        site.urls(),
        [
            "https://www.pathofexile.com/api/trade/data/static".to_owned(),
            format!("https://web.poecdn.com/api/currency-exchange/xbox/{hour}"),
        ]
    );
    let (client, _) = fake_client(Game::Poe2, |_| {
        Ok(answer(
            200,
            &json!({ "error": { "code": 1, "message": "kaput" } }),
            &[],
        ))
    });
    let error = client.currency_rates(Realm::Poe2, &currency_names(), &CancelToken::new());
    assert!(matches!(error, Err(TradeError::Api { message, .. }) if message == "kaput"));
    Ok(())
}
