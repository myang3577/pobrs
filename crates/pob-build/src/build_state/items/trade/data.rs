//! The trade search data of a game in `trade-<game>.json`: the trade stat of each mod with its
//! value range per item category (upstream `Data/QueryMods.lua`), the pseudo stats of the trade
//! site, and the names of the currency base items.

use std::collections::BTreeMap;
use std::path::Path;

use pob_core::Game;
use serde::Deserialize;

use crate::BuildError;

/// The trade stat of a mod, with the values that the mod can roll in each item category.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QueryMod {
    /// ID of the trade stat, for example `explicit.stat_3299347043`.
    pub trade_id: String,
    /// Text of the trade stat, with `#` for each value.
    pub text: String,
    /// Sign of the value in the mod line (`PoE` 1).
    #[serde(default)]
    pub sign: Option<String>,
    /// Word that the mod has in place of the word of the trade stat, such as `reduced` for
    /// `increased` (`PoE` 1).
    #[serde(default)]
    pub inverse_key: Option<String>,
    /// A negative value of the mod uses the opposite word, such as `reduced` (`PoE` 2).
    #[serde(default)]
    pub invert_on_negative: bool,
    /// A positive value of the mod has a `+` sign (`PoE` 2).
    #[serde(default)]
    pub use_positive_sign: bool,
    /// Mod line to use in place of the text of the trade stat.
    #[serde(default)]
    pub override_line: Option<String>,
    /// Mod line for the value 1.
    #[serde(default)]
    pub override_singular: Option<String>,
    /// Mod line for values other than 1 (`PoE` 2).
    #[serde(default)]
    pub override_plural: Option<String>,
    /// The lowest and the highest value of the mod in each trade category, such as `Helmet`.
    pub ranges: BTreeMap<String, [f64; 2]>,
}

/// A stat of the trade site.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TradeStat {
    /// ID of the stat, for example `pseudo.pseudo_total_life`.
    pub id: String,
    /// Text of the stat.
    pub text: String,
}

/// The trade stats that have the same types.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TradeStatGroup {
    /// The types, which are the first part of the trade stat ID, such as `explicit`.
    pub types: Vec<String>,
    /// The other part of the ID, such as `stat_3299347043`, and the text of each stat. A stat can
    /// have more than one text.
    pub stats: Vec<(String, String)>,
}

/// Another text that the game has for a trade stat, such as `an additional Arrow` for
/// `# additional Arrows`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TradeStatWording {
    /// The ID of the trade stat without its type, such as `stat_3885405204`.
    pub stat: String,
    /// The text, with `#` for each value.
    pub text: String,
    /// The value of the trade stat when the text does not have it.
    #[serde(default)]
    pub value: Option<i32>,
    /// The text shows the opposite value, such as `reduced` for `increased`.
    #[serde(default)]
    pub negated: bool,
}

/// The trade search data of a game.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TradeData {
    /// The game of the data.
    pub game: Game,
    /// The upstream commit of the export.
    pub upstream_commit: String,
    /// The query mods by mod group (such as `Explicit` or `Corrupted`) and key.
    pub query_mods: BTreeMap<String, BTreeMap<String, QueryMod>>,
    /// The pseudo stats of the trade site.
    pub pseudo_stats: Vec<TradeStat>,
    /// Every trade stat that a mod line of an item can have.
    pub stats: Vec<TradeStatGroup>,
    /// The texts of these stats that the trade site does not have.
    pub wordings: Vec<TradeStatWording>,
    /// The name of each currency and each other item on the currency exchange, by base type ID.
    pub currency_names: BTreeMap<String, String>,
}

impl TradeData {
    /// Loads `trade-<game>.json` from `dir`.
    ///
    /// # Errors
    ///
    /// Returns [`BuildError::GameData`] if the file is missing, invalid, or of another game.
    pub fn load_from_dir(game: Game, dir: &Path) -> Result<Self, BuildError> {
        let path = dir.join(format!("trade-{game}.json"));
        let read_error = |error: &dyn std::fmt::Display| {
            BuildError::GameData(format!("cannot read {}: {error}", path.display()))
        };
        let text = std::fs::read_to_string(&path).map_err(|error| read_error(&error))?;
        let data: Self = serde_json::from_str(&text).map_err(|error| read_error(&error))?;
        if data.game != game {
            return Err(BuildError::GameData(format!(
                "{} contains {} data",
                path.display(),
                data.game
            )));
        }
        Ok(data)
    }

    /// The query mods of `group`, such as `Explicit`.
    pub(super) fn group(&self, group: &str) -> impl Iterator<Item = (&str, &QueryMod)> {
        self.query_mods
            .get(group)
            .into_iter()
            .flatten()
            .map(|(key, query_mod)| (key.as_str(), query_mod))
    }
}
