//! The trade search of timeless jewels with the seeds that the Timeless Jewel finder found
//! (`TreeTab` "Open Trade URL" and `Data/TimelessJewelData/LegionTradeIds.lua`).

use pob_build::trade::TradeStatus;
use serde_json::{Value, json};

/// The conquerors of each jewel type, 1 to 11, in the order of the finder. The trade site has a
/// pseudo stat for the seed of each conqueror.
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

/// The jewel type of Militant Faith, the only type with Devotion modifiers.
const MILITANT_FAITH: u8 = 4;

/// A trade search for timeless jewels of some seeds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelessTradeSearch<'a> {
    /// Jewel type, 1 to 11.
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
    let conquerors = CONQUERORS.get(usize::from(search.jewel_type).checked_sub(1)?)?;
    let names: Vec<&str> = match search.conqueror {
        // The abyss jewels have one conqueror stat.
        _ if conquerors.len() == 1 => conquerors.to_vec(),
        Some(index) => vec![*conquerors.get(index)?],
        None => conquerors.to_vec(),
    };
    Some(
        names
            .into_iter()
            .map(|name| format!("explicit.pseudo_timeless_jewel_{name}"))
            .collect(),
    )
}

/// The number of seeds that one search finds: the trade site sorts at most 10 stat filters,
/// and allows 180 when the order does not matter.
#[must_use]
pub fn timeless_seeds_per_search(jewel_type: u8, conqueror: Option<usize>, most: bool) -> usize {
    let search = TimelessTradeSearch {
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
    if search.jewel_type == MILITANT_FAITH {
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
        assert_eq!(timeless_seeds_per_search(1, Some(0), false), 10);
        assert_eq!(timeless_seeds_per_search(1, None, false), 3);
        assert_eq!(timeless_seeds_per_search(1, None, true), 60);
        assert_eq!(timeless_seeds_per_search(8, None, true), 180);
    }
}
