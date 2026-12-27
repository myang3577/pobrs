//! Exchange prices by the name of the item, with the committed game data.

use std::sync::Arc;
use std::time::Duration;

use pob_build::CancelToken;
use pob_build::trade::TradeData;
use pob_core::Game;
use pob_fixtures::{shipped_bundle, workspace_data_dir};
use pob_trade::{
    PriceCurrency, TradeAnswer, TradeClient, TradeClock, TradeError, TradeRequest, TradeTransport,
};

use super::exchange::{ExchangeError, ExchangeItem, base_types};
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

fn ids(game: Game, name: &str) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let trade = TradeData::load_from_dir(game, &workspace_data_dir())?;
    let data = shipped_bundle(game)?;
    Ok(base_types(game, &trade.currency_names, Some(data), name))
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
    assert_eq!((decks.hour_start, decks.hour_end), (60 * 60, 2 * 60 * 60));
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
        Err(ExchangeError::Prices(TradeError::Status(403)))
    ));
}

#[test]
fn poe1_items_have_the_ids_of_the_exchange() -> TestResult {
    for (name, id) in [
        ("Chaos Orb", "Currency/CurrencyRerollRare"),
        ("Bound Fossil", "Currency/CurrencyDelveCraftingMinionsAuras"),
        (
            "A Fate Worse Than Death",
            "DivinationCards/DivinationCardAFateWorseThanDeath",
        ),
        (
            "Brush, Paint and Palette",
            "DivinationCards/DivinationCardBrushPaintandPalette",
        ),
    ] {
        assert!(
            ids(Game::Poe1, name)?.contains(&format!("Metadata/Items/{id}")),
            "{name}: {:?}",
            ids(Game::Poe1, name)?
        );
    }
    Ok(())
}

#[test]
fn poe2_items_have_the_ids_of_the_exchange() -> TestResult {
    for (name, id) in [
        ("Exalted Orb", "Currency/CurrencyAddModToRare"),
        (
            "Hayoxi's Soul Core of Heatproofing",
            "SoulCores/SoulCoreSpecial1",
        ),
        ("Amanamu's Tithe", "Gem/SupportGemAmanamusTithe"),
        ("Uncut Skill Gem (Level 19)", "Gems/SkillGemUncut19"),
        ("Uncut Spirit Gem (Level 4)", "Gems/ReservationGemUncut4"),
        ("Uncut Support Gem (Level 5)", "Gems/SupportGemUncut5"),
    ] {
        assert_eq!(ids(Game::Poe2, name)?, [format!("Metadata/Items/{id}")]);
    }
    for name in [
        "Uncut Skill Gem",
        "Uncut Skill Gem (Level x)",
        "Omen of Light",
    ] {
        assert_eq!(ids(Game::Poe2, name)?, Vec::<String>::new(), "{name}");
    }
    Ok(())
}
