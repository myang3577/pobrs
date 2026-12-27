//! Exchange prices by the name of the item, with the committed game data.

use std::sync::Arc;
use std::time::Duration;

use pob_build::CancelToken;
use pob_build::trade::TradeData;
use pob_core::Game;
use pob_fixtures::workspace_data_dir;
use pob_trade::{
    PriceCurrency, TradeAnswer, TradeClient, TradeClock, TradeError, TradeRequest, TradeTransport,
};

use super::exchange::{ExchangeError, ExchangeItem};
use crate::Sessions;
use crate::assets::AssetStore;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// 50 Stacked Decks for 200 Chaos Orbs, and 2 Divine Orbs for 400 Chaos Orbs.
const HOUR: &str = r#"{ "markets": [
  {
    "league": "Covens",
    "market_pair": [
      "Metadata/Items/DivinationCards/DivinationCardDeck",
      "Metadata/Items/Currency/CurrencyRerollRare"
    ],
    "volume_traded": {
      "Metadata/Items/DivinationCards/DivinationCardDeck": 50,
      "Metadata/Items/Currency/CurrencyRerollRare": 200
    }
  },
  {
    "league": "Covens",
    "market_pair": [
      "Metadata/Items/Currency/CurrencyRerollRare",
      "Metadata/Items/Currency/CurrencyModValues"
    ],
    "volume_traded": {
      "Metadata/Items/Currency/CurrencyRerollRare": 400,
      "Metadata/Items/Currency/CurrencyModValues": 2
    }
  }
] }"#;

/// A site that answers each request with a status and [`HOUR`].
struct Site(u16);

impl TradeTransport for Site {
    fn send(&self, _: &TradeRequest) -> Result<TradeAnswer, TradeError> {
        Ok(TradeAnswer {
            status: self.0,
            headers: Vec::new(),
            body: HOUR.to_owned(),
        })
    }
}

/// A clock that stands at the start of the third hour.
struct Clock;

impl TradeClock for Clock {
    fn now(&self) -> i64 {
        2 * 60 * 60
    }

    fn sleep(&self, _: Duration) {}
}

fn sessions() -> Sessions {
    let assets = AssetStore::default();
    for game in [Game::Poe1, Game::Poe2] {
        assets.set_data_dir(game, &workspace_data_dir());
    }
    Sessions::new(
        &std::env::temp_dir().join("pobrs-unused-user-folder"),
        assets,
    )
}

#[test]
fn a_stack_has_the_price_of_one_item_and_of_the_stack() -> TestResult {
    let client = TradeClient::new(Game::Poe1, Arc::new(Site(200)), Arc::new(Clock));
    let price = |name, count| {
        let item = ExchangeItem { name, count };
        sessions().exchange_price(&client, "Covens", item, &CancelToken::new())
    };
    let decks = price("Stacked Deck", 100)?.ok_or("no price")?;
    assert_eq!(decks.one.currency, PriceCurrency::Chaos);
    assert!((decks.one.amount - 4.0).abs() < 1e-9);
    assert_eq!(decks.stack.currency, PriceCurrency::Divine);
    assert!((decks.stack.amount - 2.0).abs() < 1e-9);
    assert_eq!(price("Mirror of Kalandra", 1)?, None);
    assert_eq!(price("", 1)?, None);
    Ok(())
}

#[test]
fn a_site_that_refuses_the_request_is_an_error() {
    let client = TradeClient::new(Game::Poe1, Arc::new(Site(403)), Arc::new(Clock));
    let item = ExchangeItem {
        name: "Stacked Deck",
        count: 1,
    };
    let price = sessions().exchange_price(&client, "Covens", item, &CancelToken::new());
    assert!(matches!(
        price,
        Err(ExchangeError::Prices(TradeError::Blocked))
    ));
}

#[test]
fn each_kind_of_item_of_the_exchange_has_its_name() -> TestResult {
    for (game, names) in [
        (
            Game::Poe1,
            [
                "Chaos Orb",
                "Bound Fossil",
                "Brush, Paint and Palette",
                "Fragment of the Hydra",
            ],
        ),
        (
            Game::Poe2,
            [
                "Exalted Orb",
                "Hayoxi's Soul Core of Heatproofing",
                "Uncut Skill Gem (Level 19)",
                "Omen of Light",
            ],
        ),
    ] {
        let trade = TradeData::load_from_dir(game, &workspace_data_dir())?;
        for name in names {
            let mut known = trade.currency_names.values();
            assert!(known.any(|known| known == name), "{game} {name}");
        }
    }
    Ok(())
}
