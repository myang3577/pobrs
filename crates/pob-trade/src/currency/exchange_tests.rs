//! The exchange prices of small cuts of the answers of the site.

use std::sync::Arc;

use pob_build::CancelToken;
use pob_core::Game;
use serde_json::{Value, json};

use super::HOUR;
use super::exchange::ExchangeHour;
use super::price::{CHAOS, CurrencyPrice, DIVINE, EXALTED, PriceCurrency};
use crate::TradeError;
use crate::test_support::{START, answer, fake_client};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const POE1: &str = include_str!("fixtures/poe1.json");
const POE2: &str = include_str!("fixtures/poe2.json");
const COVENS: &str = "Covens";
const CONQUERORS: &str = "Conquerors of Wraeclast";
const STACKED_DECK: &str = "Metadata/Items/DivinationCards/DivinationCardDeck";
const HOUSE_OF_MIRRORS: &str = "Metadata/Items/DivinationCards/DivinationCardHouseOfMirrors";
const UNCUT_SKILL_GEM: &str = "Metadata/Items/Gems/SkillGemUncut19";

/// The prices of a client of `game` whose site answers with `body`.
fn hour(game: Game, body: &str) -> Result<Arc<ExchangeHour>, Box<dyn std::error::Error>> {
    let body: Value = serde_json::from_str(body)?;
    let (client, _) = fake_client(game, move |_| Ok(answer(200, &body, &[])));
    Ok(client.exchange_hour(&CancelToken::new())?)
}

fn assert_price(price: Option<CurrencyPrice>, amount: f64, currency: PriceCurrency) {
    assert!(
        price.is_some_and(|price| {
            price.currency == currency && (price.amount / amount - 1.0).abs() < 1e-3
        }),
        "{price:?} is not {amount} {currency:?}"
    );
}

#[test]
fn a_divine_orb_has_a_price_in_the_small_currency() -> TestResult {
    let poe1 = hour(Game::Poe1, POE1)?;
    // 509314 Chaos Orbs for 2502 Divine Orbs.
    assert_price(poe1.price(COVENS, DIVINE, 1), 203.56, PriceCurrency::Chaos);
    assert_price(poe1.price(COVENS, DIVINE, 3), 610.69, PriceCurrency::Chaos);
    let poe2 = hour(Game::Poe2, POE2)?;
    // 4533752 Exalted Orbs for 12685 Divine Orbs.
    assert_price(
        poe2.price(CONQUERORS, DIVINE, 1),
        357.41,
        PriceCurrency::Exalted,
    );
    Ok(())
}

#[test]
fn the_small_currency_has_a_price_in_divine_orbs() -> TestResult {
    let poe1 = hour(Game::Poe1, POE1)?;
    assert_price(
        poe1.price(COVENS, CHAOS, 100),
        0.4913,
        PriceCurrency::Divine,
    );
    let poe2 = hour(Game::Poe2, POE2)?;
    assert_price(
        poe2.price(CONQUERORS, EXALTED, 1),
        0.002_798,
        PriceCurrency::Divine,
    );
    // A Chaos Orb is not the small currency of PoE 2: 1277600 Exalted Orbs for 83338.
    assert_price(
        poe2.price(CONQUERORS, CHAOS, 1),
        15.330,
        PriceCurrency::Exalted,
    );
    Ok(())
}

#[test]
fn a_price_is_the_average_of_the_trades_for_each_quote_currency() -> TestResult {
    let poe1 = hour(Game::Poe1, POE1)?;
    // 15145 for 54379 Chaos Orbs, and 64073 for 1449 Divine Orbs of 203.56 Chaos Orbs.
    assert_price(
        poe1.price(COVENS, STACKED_DECK, 1),
        4.4099,
        PriceCurrency::Chaos,
    );
    let poe2 = hour(Game::Poe2, POE2)?;
    // 1698 for 1849 Chaos Orbs, 280 for 15 Divine Orbs, and 1991 for 24076 Exalted Orbs.
    assert_price(
        poe2.price(CONQUERORS, UNCUT_SKILL_GEM, 1),
        14.558,
        PriceCurrency::Exalted,
    );
    Ok(())
}

#[test]
fn a_stack_has_its_own_currency() -> TestResult {
    let poe1 = hour(Game::Poe1, POE1)?;
    // 86 for 24818 Divine Orbs, with no trade for Chaos Orbs.
    assert_price(
        poe1.price(COVENS, HOUSE_OF_MIRRORS, 1),
        288.58,
        PriceCurrency::Divine,
    );
    assert_price(
        poe1.price(COVENS, STACKED_DECK, 100),
        2.1664,
        PriceCurrency::Divine,
    );
    Ok(())
}

#[test]
fn an_item_without_a_trade_in_the_league_has_no_price() -> TestResult {
    let poe1 = hour(Game::Poe1, POE1)?;
    // The market of this key has stock, but no trade.
    let key = "Metadata/Items/MapFragments/AbyssPinnacleKeySearching";
    assert_eq!(poe1.price("Standard", key, 1), None);
    assert_eq!(poe1.price("Standard", STACKED_DECK, 1), None);
    assert_eq!(poe1.price("Hardcore", DIVINE, 1), None);
    assert_price(
        poe1.price("Standard", DIVINE, 1),
        721.42,
        PriceCurrency::Chaos,
    );
    Ok(())
}

#[test]
fn an_item_id_matches_without_its_case() -> TestResult {
    let poe1 = hour(Game::Poe1, POE1)?;
    let price = poe1.price(COVENS, HOUSE_OF_MIRRORS, 1);
    assert!(price.is_some());
    assert_eq!(
        poe1.price(COVENS, &HOUSE_OF_MIRRORS.to_ascii_uppercase(), 1),
        price
    );
    Ok(())
}

#[test]
fn the_clones_of_a_client_fetch_an_hour_one_time() -> TestResult {
    let body: Value = serde_json::from_str(POE2)?;
    let (client, site) = fake_client(Game::Poe2, move |_| Ok(answer(200, &body, &[])));
    let cancel = CancelToken::new();
    let first = client.exchange_hour(&cancel)?;
    assert!(Arc::ptr_eq(&first, &client.clone().exchange_hour(&cancel)?));
    let start = (START / HOUR - 1) * HOUR;
    assert_eq!(first.start(), start);
    assert_eq!(
        site.urls(),
        [format!(
            "https://web.poecdn.com/api/currency-exchange/poe2/{start}"
        )]
    );
    site.wait(HOUR);
    assert_eq!(client.exchange_hour(&cancel)?.start(), start + HOUR);
    assert_eq!(site.urls().len(), 2);
    Ok(())
}

#[test]
fn an_hour_without_trades_has_the_prices_of_the_hour_before() -> TestResult {
    let body: Value = serde_json::from_str(POE1)?;
    let last = (START / HOUR - 1) * HOUR;
    // The site has the hour before the last one, and never writes the later ones.
    let (client, site) = fake_client(Game::Poe1, move |request| {
        let has_trades = request.url.ends_with(&format!("/{}", last - HOUR));
        let empty = json!({ "markets": [] });
        Ok(answer(200, if has_trades { &body } else { &empty }, &[]))
    });
    let cancel = CancelToken::new();
    let first = client.exchange_hour(&cancel)?;
    assert_eq!(first.start(), last - HOUR);
    assert!(first.price(COVENS, DIVINE, 1).is_some());
    assert_eq!(site.urls().len(), 2);

    assert!(Arc::ptr_eq(&first, &client.exchange_hour(&cancel)?));
    assert_eq!(
        site.urls().len(),
        3,
        "only the last hour is requested again"
    );
    Ok(())
}

#[test]
fn an_error_is_not_kept() {
    let cancel = CancelToken::new();
    let (client, site) = fake_client(Game::Poe1, |_| Ok(answer(503, &json!({}), &[])));
    for _ in 0..2 {
        assert_eq!(client.exchange_hour(&cancel), Err(TradeError::Status(503)));
    }
    assert_eq!(site.urls().len(), 2);
    let (client, _) = fake_client(Game::Poe1, |_| Ok(answer(200, &json!([]), &[])));
    assert_eq!(client.exchange_hour(&cancel), Err(TradeError::BadAnswer));
}
