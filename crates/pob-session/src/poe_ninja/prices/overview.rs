//! The league list and the item overviews of poe.ninja (<https://poe.ninja/docs/api>).

use std::collections::HashMap;

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC};
use pob_core::Game;
use pob_trade::PriceCurrency;
use serde::{Deserialize, Serialize};

/// The characters that the name of an item page keeps unencoded.
pub(super) const PATH_SEGMENT: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b':');

/// A league with prices.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct League {
    /// The league of a request.
    pub(super) id: String,
    /// The name, which is the name of the trade site.
    pub(super) name: String,
}

impl League {
    /// Whether it is the league `name` of the trade site.
    pub(super) fn is(&self, name: &str) -> bool {
        self.id == name || self.name == name
    }

    /// The league in the address of a page, for example `covenshc` for `Hardcore Covens`.
    pub(super) fn page_name(&self) -> String {
        let hardcore = ["Hardcore ", "HC "]
            .iter()
            .find_map(|prefix| self.name.strip_prefix(prefix));
        let mut page: String = hardcore
            .unwrap_or(&self.name)
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .map(|letter| letter.to_ascii_lowercase())
            .collect();
        if hardcore.is_some() {
            page.push_str("hc");
        }
        page
    }
}

/// The leagues in the answer `json`.
pub(super) fn parse_leagues(json: &str) -> Result<Vec<League>, serde_json::Error> {
    serde_json::from_str(json)
}

/// The price of one kind of an item. A field is `None` when poe.ninja does not have it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Line {
    pub(super) name: String,
    pub(super) base_type: Option<String>,
    /// What makes the price differ from other lines with the same name.
    pub(super) variant: Option<String>,
    /// The required level. It is the item level for a base type.
    pub(super) level_required: Option<u32>,
    pub(super) gem_level: Option<u32>,
    pub(super) gem_quality: Option<u32>,
    pub(super) links: Option<u32>,
    pub(super) corrupted: Option<bool>,
    /// The name of the page.
    pub(super) details_id: String,
    /// The price in the currency of small prices of the game.
    pub(super) small: Option<f64>,
    pub(super) divines: Option<f64>,
    /// The change on each of the last 7 days since the first of them, in percent. A day without a
    /// price is `None`. Empty without the price of two days.
    pub(super) trend: Vec<Option<f64>>,
}

#[derive(Deserialize)]
struct Overview {
    /// The currencies of the prices (`PoE` 2).
    core: Option<Core>,
    lines: Vec<OverviewLine>,
}

/// The currencies of the prices of `PoE` 2.
#[derive(Deserialize)]
struct Core {
    /// The ID of the currency of `primaryValue`.
    primary: String,
    /// How many items of another currency have the value of one item of `primary`.
    rates: HashMap<String, f64>,
}

impl Core {
    /// The amount of `currency` for `primary` items of the primary currency.
    fn convert(&self, primary: f64, currency: PriceCurrency) -> Option<f64> {
        if self.primary == currency.id() {
            return Some(primary);
        }
        self.rates.get(currency.id()).map(|rate| primary * rate)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OverviewLine {
    name: String,
    base_type: Option<String>,
    variant: Option<String>,
    level_required: Option<u32>,
    gem_level: Option<u32>,
    gem_quality: Option<u32>,
    links: Option<u32>,
    corrupted: Option<bool>,
    details_id: String,
    chaos_value: Option<f64>,
    divine_value: Option<f64>,
    primary_value: Option<f64>,
    spark_line: Option<SparkLine>,
}

/// The change of the price on each of the last 7 days since the first of them, in percent.
#[derive(Deserialize)]
struct SparkLine {
    data: Vec<Option<f64>>,
}

impl SparkLine {
    /// The changes. They need the price of two days.
    fn trend(self) -> Vec<Option<f64>> {
        if self.data.iter().flatten().count() > 1 {
            self.data
        } else {
            Vec::new()
        }
    }
}

impl OverviewLine {
    fn into_line(self, game: Game, core: Option<&Core>) -> Line {
        let (small, divines) = match game {
            Game::Poe1 => (self.chaos_value, self.divine_value),
            Game::Poe2 => {
                let convert = |currency| core?.convert(self.primary_value?, currency);
                (
                    convert(PriceCurrency::small(game)),
                    convert(PriceCurrency::Divine),
                )
            }
        };
        Line {
            name: self.name,
            base_type: self.base_type,
            variant: self.variant,
            level_required: self.level_required,
            gem_level: self.gem_level,
            gem_quality: self.gem_quality,
            links: self.links,
            corrupted: self.corrupted,
            details_id: self.details_id,
            small,
            divines,
            trend: self.spark_line.map_or_else(Vec::new, SparkLine::trend),
        }
    }
}

/// The prices in the item overview `json` of `game`.
pub(super) fn parse_lines(game: Game, json: &str) -> Result<Vec<Line>, serde_json::Error> {
    let Overview { core, lines } = serde_json::from_str(json)?;
    Ok(lines
        .into_iter()
        .map(|line| line.into_line(game, core.as_ref()))
        .collect())
}
