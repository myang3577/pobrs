//! The price of an item on the currency exchange in the game.

use std::collections::BTreeMap;

use pob_build::CancelToken;
use pob_core::Game;
use pob_data_gen::game_data::GameDataBundle;
use pob_trade::{CurrencyPrice, TradeClient, TradeError};

use crate::{SessionError, Sessions};

/// The start of the base type ID of each divination card.
const DIVINATION_CARD: &str = "Metadata/Items/DivinationCards/DivinationCard";

/// The names of the uncut gems of `PoE` 2 without the level, with the start of the base type ID.
const UNCUT_GEMS: [(&str, &str); 3] = [
    ("Uncut Skill Gem", "Metadata/Items/Gems/SkillGemUncut"),
    (
        "Uncut Spirit Gem",
        "Metadata/Items/Gems/ReservationGemUncut",
    ),
    ("Uncut Support Gem", "Metadata/Items/Gems/SupportGemUncut"),
];

/// A stack of items that the currency exchange can have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExchangeItem<'a> {
    /// The name of the item, for example `Divine Orb` or `Uncut Skill Gem (Level 19)`.
    pub name: &'a str,
    /// Number of items in the stack.
    pub count: u32,
}

/// The average price of an item in one hour of the currency exchange.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExchangePrice {
    /// The price of one item.
    pub one: CurrencyPrice,
    /// The price of the stack. A large stack can be in another currency than one item.
    pub stack: CurrencyPrice,
    /// The start of the hour of the trades, in seconds since the Unix epoch.
    pub hour_start: i64,
    /// The end of the hour of the trades, in seconds since the Unix epoch.
    pub hour_end: i64,
}

/// Why the currency exchange gave no answer about an item.
#[derive(Debug, thiserror::Error)]
pub enum ExchangeError {
    /// The names of the items did not load.
    #[error(transparent)]
    Names(#[from] SessionError),
    /// The prices did not load.
    #[error(transparent)]
    Prices(#[from] TradeError),
}

impl Sessions {
    /// The price of `item` in `league` in the last full hour of the currency exchange. `client` is
    /// the trade client of the game, which keeps the prices of the hour. `None` when the exchange
    /// does not have the item, or had no trade of it. The call blocks until the answer comes.
    ///
    /// # Errors
    ///
    /// Returns an error if the trade data of the game or the prices of the exchange do not load.
    pub fn exchange_price(
        &self,
        client: &TradeClient,
        league: &str,
        item: ExchangeItem<'_>,
        cancel: &CancelToken,
    ) -> Result<Option<ExchangePrice>, ExchangeError> {
        let game = client.game();
        let loaded = self.game_data();
        let trade = loaded.trade(game, self.assets().data_dir(game).as_deref())?;
        let data = loaded.games().iter().find(|data| data.game == game);
        let data = data.map(|data| &data.data);
        let base_types = base_types(game, &trade.currency_names, data, item.name);
        if base_types.is_empty() {
            return Ok(None);
        }
        let hour = client.exchange_hour(cancel)?;
        Ok(base_types.iter().find_map(|base_type| {
            Some(ExchangePrice {
                one: hour.price(league, base_type, 1)?,
                stack: hour.price(league, base_type, item.count)?,
                hour_start: hour.start(),
                hour_end: hour.end(),
            })
        }))
    }
}

/// The base type IDs that an item named `name` can have. `currency_names` and `data` do not have
/// the divination cards and the uncut gems, but the ID of each has its name.
pub(super) fn base_types(
    game: Game,
    currency_names: &BTreeMap<String, String>,
    data: Option<&GameDataBundle>,
    name: &str,
) -> Vec<String> {
    let currencies = currency_names
        .iter()
        .filter(|(_, currency)| *currency == name)
        .map(|(id, _)| id.clone());
    let gem = data
        .and_then(|data| data.gem_by_name(name))
        .map(|gem| gem.game_id.clone());
    let runes = data.into_iter().flat_map(|data| &data.runes);
    let runes = runes
        .filter(|rune| rune.name == name)
        .map(|rune| rune.base_id.clone());
    let from_name = match game {
        Game::Poe1 => divination_card(name),
        Game::Poe2 => uncut_gem(name),
    };
    currencies
        .chain(gem)
        .chain(runes)
        .chain(from_name)
        .collect()
}

/// The ID that a divination card named `name` has: the name without spaces and punctuation. The
/// exchange does not have the ID when the item is not a card.
fn divination_card(name: &str) -> Option<String> {
    let letters: String = name.chars().filter(char::is_ascii_alphanumeric).collect();
    (!letters.is_empty()).then(|| format!("{DIVINATION_CARD}{letters}"))
}

/// The ID of the uncut gem `name`, which ends with the level.
fn uncut_gem(name: &str) -> Option<String> {
    let (kind, level) = name.strip_suffix(')')?.split_once(" (Level ")?;
    let level: u32 = level.parse().ok()?;
    let (_, id) = UNCUT_GEMS.iter().find(|(gem, _)| *gem == kind)?;
    Some(format!("{id}{level}"))
}
