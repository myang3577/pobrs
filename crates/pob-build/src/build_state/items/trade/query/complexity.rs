//! The complexity of a query. The trade site of each game counts it in its own way, and rejects a
//! query above its limit.

use pob_core::Game;
use serde_json::{Map, Value};

/// How the trade site of a game counts and limits the complexity of a query.
struct ComplexityRules {
    /// The highest complexity that the site accepts.
    limit: usize,
    /// The complexity that stays free for the filters that find one listing of the search.
    reserved: usize,
    /// The complexity of one stat filter.
    stat: usize,
    /// The complexity of a query.
    count: fn(&Value) -> usize,
}

const POE1: ComplexityRules = ComplexityRules {
    limit: 200,
    reserved: 4,
    stat: 4,
    count: poe1_complexity,
};

const POE2: ComplexityRules = ComplexityRules {
    limit: 250,
    reserved: POE2_FILTER,
    stat: POE2_FILTER,
    count: poe2_complexity,
};

/// The complexity of a stat filter, a property filter, or a name (`PoE` 2).
const POE2_FILTER: usize = 5;

/// The number of weighted stat filters that fit in `query`, which has none yet.
pub(super) fn weighted_filter_capacity(game: Game, query: &Value) -> usize {
    let rules = match game {
        Game::Poe1 => &POE1,
        Game::Poe2 => &POE2,
    };
    rules
        .limit
        .saturating_sub(rules.reserved)
        .saturating_sub((rules.count)(query))
        / rules.stat
}

/// The filter groups of a query by name, each with its filters.
fn filter_sections(query: &Value) -> impl Iterator<Item = (&str, &Map<String, Value>)> {
    query["filters"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(name, section)| Some((name.as_str(), section["filters"].as_object()?)))
}

/// The number of stat filters in each stat group of a query, with the type of the group.
fn stat_groups(query: &Value) -> impl Iterator<Item = (&str, usize)> {
    query["stats"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|group| {
            (
                group["type"].as_str().unwrap_or_default(),
                group["filters"].as_array().map_or(0, Vec::len),
            )
        })
}

/// The number of names that a query has: its item name and its base type.
fn name_count(query: &Value) -> usize {
    ["name", "type"]
        .into_iter()
        .filter(|key| query.get(key).is_some())
        .count()
}

fn poe1_complexity(query: &Value) -> usize {
    const WEIGHTED_GROUP: usize = 54;
    const AND_GROUP: usize = 4;
    const CATEGORY_AND_RARITY: usize = 4;
    const FILTER: usize = 3;
    const NAME: usize = 2;
    let filters: usize = filter_sections(query)
        .filter(|(name, _)| *name != "type_filters")
        .map(|(_, filters)| filters.len())
        .sum();
    let stats: usize = stat_groups(query).map(|(_, filters)| filters).sum();
    WEIGHTED_GROUP
        + AND_GROUP
        + CATEGORY_AND_RARITY
        + FILTER * filters
        + NAME * name_count(query)
        + POE1.stat * stats
}

fn poe2_complexity(query: &Value) -> usize {
    const BASE: usize = 20;
    const WEIGHTED_GROUP: usize = 40;
    /// A stat group that is not weighted, or a group of property filters.
    const GROUP: usize = 5;
    const ACCOUNT: usize = 150;
    let stats: usize = stat_groups(query)
        .map(|(kind, filters)| {
            let group = if kind == "weight" {
                WEIGHTED_GROUP
            } else {
                GROUP
            };
            group + POE2_FILTER * filters
        })
        .sum();
    let filters: usize = filter_sections(query)
        .map(|(_, filters)| {
            GROUP
                + filters
                    .keys()
                    .map(|name| match name.as_str() {
                        "account" => ACCOUNT,
                        "price" => 0,
                        _ => POE2_FILTER,
                    })
                    .sum::<usize>()
        })
        .sum();
    BASE + stats + filters + POE2_FILTER * name_count(query)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn each_game_counts_the_parts_of_a_query_in_its_own_way() {
        let query = json!({
            "name": "Watcher's Eye",
            "filters": {
                "type_filters": { "filters": { "category": {}, "rarity": {} } },
                "trade_filters": { "filters": { "account": {}, "price": {} } },
                "req_filters": { "filters": { "lvl": {} } },
            },
            "stats": [
                { "type": "weight", "filters": [{}, {}] },
                { "type": "and", "filters": [{}] },
            ],
        });
        assert_eq!(poe1_complexity(&query), 54 + 4 + 4 + 3 * 3 + 2 + 4 * 3);
        assert_eq!(
            poe2_complexity(&query),
            20 + (40 + 10) + (5 + 5) + (5 + 10) + (5 + 150) + (5 + 5) + 5
        );
    }

    #[test]
    fn a_query_without_room_takes_no_weighted_filter() {
        let required: Vec<Value> = (0..60).map(|_| json!({})).collect();
        let query = json!({ "stats": [{ "type": "and", "filters": required }] });
        for game in [Game::Poe1, Game::Poe2] {
            assert_eq!(weighted_filter_capacity(game, &query), 0);
        }
    }
}
