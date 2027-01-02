//! The trade search of timeless jewels with the seeds that the Timeless Jewel finder found
//! (`TreeTab` "Open Trade URL" and `Data/TimelessJewelData/LegionTradeIds.lua`).

use pob_build::trade::TradeStatus;
use pob_core::Game;
use serde_json::{Value, json};

/// The conquerors of each `PoE` 1 jewel type, 1 to 11, in the order of the finder. The trade site
/// has a pseudo stat for the seed of each conqueror.
const CONQUERORS: [&[&str]; 11] = [
    &["doryani", "xibaqua", "ahuana"],
    &["kaom", "rakiata", "akoya"],
    &["asenath", "nasima", "balbala"],
    &["avarius", "dominus", "maxarius"],
    &["cadiro", "victario", "caspiro"],
    &["vorana", "uhtred", "medved"],
    &["tecrod"],
    &["ulaman"],
    &["kurgal"],
    &["amanamu"],
    &["zorath"],
];

/// The first `PoE` 2 jewel type.
const HEROIC_TRAGEDY: u8 = 6;

/// The options of the stat for the seed of each conqueror of each `PoE` 2 jewel type, in the order
/// of the finder.
const POE2_CONQUERORS: [&[u32]; 2] = [&[21, 22, 23], &[24, 25, 26, 27, 28]];

/// The trade stats of the Devotion modifiers of Militant Faith, in the order of the finder.
const DEVOTION: [&str; 16] = [
    "explicit.stat_2566390555",
    "explicit.stat_2697019412",
    "explicit.stat_970844066",
    "explicit.stat_1724614884",
    "explicit.stat_3103189267",
    "explicit.stat_1910205563",
    "explicit.stat_1810368194",
    "explicit.stat_730530528",
    "explicit.stat_4235333770",
    "explicit.stat_3808469650",
    "explicit.stat_2830135449",
    "explicit.stat_2042813020",
    "explicit.stat_3293275880",
    "explicit.stat_2585926696",
    "explicit.stat_2803981661",
    "explicit.stat_1355915086",
];

/// The jewel type of Militant Faith in `PoE` 1, the only type with Devotion modifiers.
const MILITANT_FAITH: u8 = 4;

/// A trade search for timeless jewels of some seeds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelessTradeSearch<'a> {
    /// The game of the jewel.
    pub game: Game,
    /// Jewel type of the finder.
    pub jewel_type: u8,
    /// The conqueror, from 0 in the order of the jewel type. `None` is any conqueror.
    pub conqueror: Option<usize>,
    /// The seeds to find.
    pub seeds: &'a [u32],
    /// The Devotion modifiers that a Militant Faith needs, from 0.
    pub devotion: [Option<usize>; 2],
    /// How the sellers trade.
    pub status: TradeStatus,
}

/// The trade stats of the seed of `search`: one for the conqueror, or one for each conqueror of
/// a jewel type with a choice.
fn seed_stats(search: &TimelessTradeSearch<'_>) -> Option<Vec<String>> {
    let jewel_type = usize::from(search.jewel_type);
    let stats: Vec<String> = match search.game {
        Game::Poe1 => CONQUERORS
            .get(jewel_type.checked_sub(1)?)?
            .iter()
            .map(|name| format!("explicit.pseudo_timeless_jewel_{name}"))
            .collect(),
        Game::Poe2 => POE2_CONQUERORS
            .get(jewel_type.checked_sub(usize::from(HEROIC_TRAGEDY))?)?
            .iter()
            .map(|option| format!("explicit.stat_3418580811|{option}"))
            .collect(),
    };
    match search.conqueror {
        // The abyss jewels of `PoE` 1 have one conqueror stat.
        Some(index) if stats.len() > 1 => Some(vec![stats.get(index)?.clone()]),
        _ => Some(stats),
    }
}

/// The number of seeds that one search finds: the trade site sorts at most 10 stat filters,
/// and allows 180 when the order does not matter.
#[must_use]
pub fn timeless_seeds_per_search(
    (game, jewel_type): (Game, u8),
    conqueror: Option<usize>,
    most: bool,
) -> usize {
    let search = TimelessTradeSearch {
        game,
        jewel_type,
        conqueror,
        seeds: &[],
        devotion: [None, None],
        status: TradeStatus::default(),
    };
    let per_seed = seed_stats(&search).map_or(1, |stats| stats.len().max(1));
    let filters = if most { 180 } else { 10 };
    (filters / per_seed).max(1)
}

/// The query of the trade site that finds a jewel with one of the seeds of `search`, or `None`
/// for an unknown jewel type or conqueror.
#[must_use]
pub fn timeless_query(search: &TimelessTradeSearch<'_>) -> Option<Value> {
    let stats = seed_stats(search)?;
    let filters: Vec<Value> = search
        .seeds
        .iter()
        .flat_map(|seed| {
            stats
                .iter()
                .map(move |id| json!({ "id": id, "value": { "min": seed, "max": seed } }))
        })
        .collect();
    let mut groups = vec![json!({ "type": "count", "value": { "min": 1 }, "filters": filters })];
    if search.game == Game::Poe1 && search.jewel_type == MILITANT_FAITH {
        let devotion: Vec<Value> = search
            .devotion
            .iter()
            .flatten()
            .filter_map(|index| DEVOTION.get(*index))
            .map(|id| json!({ "id": id }))
            .collect();
        if !devotion.is_empty() {
            groups.push(json!({ "type": "and", "filters": devotion }));
        }
    }
    Some(json!({ "status": { "option": search.status.id() }, "stats": groups }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn search(jewel_type: u8, conqueror: Option<usize>) -> TimelessTradeSearch<'static> {
        TimelessTradeSearch {
            game: Game::Poe1,
            jewel_type,
            conqueror,
            seeds: &[100, 200],
            devotion: [Some(0), None],
            status: TradeStatus::Available,
        }
    }

    #[test]
    fn finds_each_seed_for_the_conqueror_or_any_conqueror() -> Result<(), &'static str> {
        let one = timeless_query(&search(1, Some(1))).ok_or("no query")?;
        assert_eq!(one["status"]["option"], "available");
        let filters = &one["stats"][0]["filters"];
        assert_eq!(filters.as_array().map(Vec::len), Some(2));
        assert_eq!(filters[0]["id"], "explicit.pseudo_timeless_jewel_xibaqua");
        assert_eq!(filters[1]["value"], json!({ "min": 200, "max": 200 }));
        let any = timeless_query(&search(1, None)).ok_or("no query")?;
        assert_eq!(any["stats"][0]["filters"].as_array().map(Vec::len), Some(6));
        // Only Militant Faith has Devotion modifiers.
        assert_eq!(any["stats"].as_array().map(Vec::len), Some(1));
        let faith = timeless_query(&search(4, Some(0))).ok_or("no query")?;
        assert_eq!(
            faith["stats"][1],
            json!({ "type": "and", "filters": [{ "id": "explicit.stat_2566390555" }] })
        );
        assert_eq!(timeless_query(&search(12, None)), None);
        Ok(())
    }

    #[test]
    fn one_search_holds_ten_or_most_stat_filters() {
        let seeds = |jewel, conqueror, most| timeless_seeds_per_search(jewel, conqueror, most);
        assert_eq!(seeds((Game::Poe1, 1), Some(0), false), 10);
        assert_eq!(seeds((Game::Poe1, 1), None, false), 3);
        assert_eq!(seeds((Game::Poe1, 1), None, true), 60);
        assert_eq!(seeds((Game::Poe1, 8), None, true), 180);
        assert_eq!(seeds((Game::Poe2, 6), None, false), 3);
        assert_eq!(seeds((Game::Poe2, 7), None, false), 2);
        assert_eq!(seeds((Game::Poe2, 7), Some(4), false), 10);
    }

    #[test]
    fn a_poe2_search_takes_the_option_of_the_conqueror() -> Result<(), &'static str> {
        let poe2 = |jewel_type, conqueror| TimelessTradeSearch {
            game: Game::Poe2,
            ..search(jewel_type, conqueror)
        };
        let olroth = timeless_query(&poe2(6, Some(2))).ok_or("no query")?;
        assert_eq!(
            olroth["stats"],
            json!([{ "type": "count", "value": { "min": 1 }, "filters": [
                { "id": "explicit.stat_3418580811|23", "value": { "min": 100, "max": 100 } },
                { "id": "explicit.stat_3418580811|23", "value": { "min": 200, "max": 200 } }
            ] }])
        );
        let any = timeless_query(&poe2(7, None)).ok_or("no query")?;
        let filters = any["stats"][0]["filters"].as_array().ok_or("no filters")?;
        assert_eq!(filters.len(), 10);
        assert_eq!(filters[0]["id"], "explicit.stat_3418580811|24");
        assert_eq!(timeless_query(&poe2(1, None)), None);
        Ok(())
    }
}
