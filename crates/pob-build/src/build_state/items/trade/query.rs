//! The query of a weighted trade search (`TradeQueryGenerator:FinishQuery`).

use std::collections::{BTreeMap, HashSet};

use pob_core::Game;
use serde_json::{Map, Value, json};

use super::options::{TradeQueryOptions, TradeStatFilter};
use crate::BuildError;
use pob_core::item::stat_hash::hash_stats;

/// The complexity that the trade site allows a query, less the complexity of the weighted group
/// (54), the category and rarity filters (4), and the `and` group (4).
const COMPLEXITY_BUDGET: i64 = 200 - 54 - 4 - 4;
/// The complexity that the stat filters leave for the account and the price.
const RESERVED_COMPLEXITY: i64 = 8;
/// The complexity of one stat filter.
const STAT_COMPLEXITY: i64 = 4;
/// The complexity of one other filter.
const FILTER_COMPLEXITY: i64 = 3;

/// The weight of one trade stat in the weighted sum of a search.
#[derive(Debug, Clone, PartialEq)]
pub struct TradeModWeight {
    /// ID of the trade stat.
    pub trade_id: String,
    /// Weight of one point of the stat.
    pub weight: f64,
    /// The change of the weighted stats that the tested value of the mod gives, times 1000.
    pub mean_stat_diff: f64,
    /// The mod has the opposite sign of the trade stat (`PoE` 1).
    pub invert: bool,
}

/// The items that a query finds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum QueryKind<'a> {
    /// Items that are not unique, of the `category` option of the trade site.
    Category(&'a str),
    /// One unique item, of a base type and a category if it has them.
    Unique {
        /// Name of the item.
        name: &'a str,
        /// Base type of the item.
        base_type: Option<&'a str>,
        /// The `category` option of the trade site.
        category: Option<&'a str>,
    },
}

/// The complexity of the name or the base type of a unique search.
const NAME_COMPLEXITY: i64 = 2;

/// What a query searches for, apart from the options.
pub(super) struct QueryTarget<'a> {
    /// The items that the query finds.
    pub(super) kind: QueryKind<'a>,
    /// The lowest weighted sum of the results.
    pub(super) min_weight: f64,
    /// The weights, best first.
    pub(super) weights: &'a [TradeModWeight],
}

/// Trade stats of single resistances and attributes, by stat hash, and the pseudo stats that
/// also count their hybrid stats (`PoE` 1).
const POE1_PSEUDO_STATS: [(&str, &str); 7] = [
    ("3372524247", "pseudo.pseudo_total_fire_resistance"),
    ("4220027924", "pseudo.pseudo_total_cold_resistance"),
    ("1671376347", "pseudo.pseudo_total_lightning_resistance"),
    ("2923486259", "pseudo.pseudo_total_chaos_resistance"),
    ("4080418644", "pseudo.pseudo_total_strength"),
    ("3261801346", "pseudo.pseudo_total_dexterity"),
    ("328541901", "pseudo.pseudo_total_intelligence"),
];

/// Hashes of the trade stats that the pseudo stats already count: all resistances, all
/// attributes, and the hybrid resistances and attributes (`PoE` 1).
fn poe1_ignored_stats() -> HashSet<String> {
    let mut ignored: HashSet<String> = ["2901986750", "1379411836", "2897413282"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    let elements = ["fire", "cold", "lightning", "chaos"];
    let attributes = ["dexterity", "strength", "intelligence"];
    let resistances = elements.iter().flat_map(|first| {
        elements
            .iter()
            .map(move |second| format!("{first}_and_{second}_damage_resistance_%"))
    });
    let hybrid_attributes = attributes.iter().flat_map(|first| {
        attributes.iter().flat_map(move |second| {
            ["base", "additional"].map(|prefix| format!("{prefix}_{first}_and_{second}"))
        })
    });
    for stat in resistances.chain(hybrid_attributes) {
        ignored.insert(hash_stats(&[stat.as_str()]).to_string());
    }
    ignored
}

/// The stat hash of a trade stat ID, such as `3299347043` of `explicit.stat_3299347043`.
fn stat_hash(trade_id: &str) -> &str {
    let rest = trade_id.split_once("stat_").map_or("", |(_, rest)| rest);
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    &rest[..end]
}

/// The weighted stat filters, best first. The hybrid stats go out, and single resistances and
/// attributes become their pseudo stats with the highest weight (`PoE` 1).
fn stat_filters(game: Game, weights: &[TradeModWeight]) -> Vec<Value> {
    let (ignored, pseudo): (HashSet<String>, BTreeMap<&str, &str>) = match game {
        Game::Poe1 => (
            poe1_ignored_stats(),
            POE1_PSEUDO_STATS.into_iter().collect(),
        ),
        // The PoE 2 pseudo stats also count augments, so PoE 2 uses none.
        Game::Poe2 => (HashSet::new(), BTreeMap::new()),
    };
    let mut filters: Vec<(String, f64)> = Vec::new();
    for entry in weights {
        let hash = stat_hash(&entry.trade_id);
        if ignored.contains(hash) {
            continue;
        }
        let weight = if entry.invert {
            -entry.weight
        } else {
            entry.weight
        };
        let Some(&pseudo_id) = pseudo.get(hash) else {
            filters.push((entry.trade_id.clone(), weight));
            continue;
        };
        match filters.iter_mut().find(|(id, _)| id == pseudo_id) {
            Some((_, known)) => *known = known.max(weight),
            None => filters.push((pseudo_id.to_owned(), weight)),
        }
    }
    filters
        .into_iter()
        .map(|(id, weight)| json!({ "id": id, "value": { "weight": weight } }))
        .collect()
}

fn stat_filter_json(filter: &TradeStatFilter) -> Value {
    let value = filter
        .min
        .map_or_else(|| json!({}), |min| json!({ "min": min }));
    json!({ "id": filter.trade_id, "value": value })
}

/// The filters of the trade site for `options` (`trade_filters` and `socket_filters`), and
/// the number of option filters.
fn trade_and_socket_filters(
    game: Game,
    options: &TradeQueryOptions,
    kind: QueryKind<'_>,
) -> (Map<String, Value>, i64) {
    let mut filters = Map::new();
    let mut count = 0;
    let mut trade = Map::new();
    if let Some(price) = options
        .max_price
        .as_ref()
        .filter(|price| price.amount > 0.0)
    {
        let mut price_json = json!({ "max": price.amount });
        if let Some(currency) = &price.currency {
            price_json["option"] = json!(currency);
        }
        trade.insert("price".to_owned(), price_json);
    }
    if let Some(account) = &options.account {
        trade.insert("account".to_owned(), json!({ "input": account }));
    }
    if !trade.is_empty() {
        count += trade.len();
        filters.insert("trade_filters".to_owned(), json!({ "filters": trade }));
    }
    let sockets = options.sockets.filter(|&sockets| sockets > 0);
    let mut socket = Map::new();
    let key = match game {
        Game::Poe1 => {
            if let Some(sockets) = sockets {
                socket.insert(
                    "sockets".to_owned(),
                    json!({ "min": sockets, "max": sockets }),
                );
            }
            if let Some(links) = options.links.filter(|&links| links > 0) {
                socket.insert("links".to_owned(), json!({ "min": links, "max": links }));
            }
            "socket_filters"
        }
        Game::Poe2 => {
            if let Some(sockets) = sockets {
                socket.insert("rune_sockets".to_owned(), json!({ "min": sockets }));
            }
            if let Some(ward) = min_ward(options, kind) {
                socket.insert("ward".to_owned(), json!({ "min": ward }));
            }
            "equipment_filters"
        }
    };
    if !socket.is_empty() {
        count += socket.len();
        filters.insert(
            key.to_owned(),
            json!({ "disabled": false, "filters": socket }),
        );
    }
    (filters, i64::try_from(count).unwrap_or(i64::MAX))
}

/// The lowest Runic Ward of the options, if the items of `kind` can have it.
fn min_ward(options: &TradeQueryOptions, kind: QueryKind<'_>) -> Option<u32> {
    options.min_ward.filter(|&ward| ward > 0 && has_ward(kind))
}

/// Whether the items of `kind` can have Runic Ward.
fn has_ward(kind: QueryKind<'_>) -> bool {
    let (QueryKind::Category(category)
    | QueryKind::Unique {
        category: Some(category),
        ..
    }) = kind
    else {
        return false;
    };
    category.starts_with("armour.") && !matches!(category, "armour.quiver" | "armour.buckler")
}

/// The `type_filters` group of `kind`, if it has one.
fn type_filters(kind: QueryKind<'_>) -> Option<Value> {
    let (category, rarity) = match kind {
        QueryKind::Category(category) => (category, "nonunique"),
        QueryKind::Unique { category, .. } => (category?, "unique"),
    };
    Some(
        json!({ "filters": { "category": { "option": category }, "rarity": { "option": rarity } } }),
    )
}

/// The filter groups of the options, and their complexity.
fn option_filters(
    game: Game,
    options: &TradeQueryOptions,
    kind: QueryKind<'_>,
) -> (Map<String, Value>, i64) {
    let (mut filters, mut count) = trade_and_socket_filters(game, options, kind);
    if let Some(types) = type_filters(kind) {
        filters.insert("type_filters".to_owned(), types);
    }
    if !options.include_mirrored {
        count += 1;
        let mirrored = json!({ "disabled": false, "filters": { "mirrored": false } });
        filters.insert("misc_filters".to_owned(), mirrored);
    }
    if let Some(level) = options.max_level.filter(|&level| level > 0) {
        count += 1;
        let level = json!({ "disabled": false, "filters": { "lvl": { "max": level } } });
        filters.insert("req_filters".to_owned(), level);
    }
    (filters, FILTER_COMPLEXITY * count)
}

/// The query of a weighted search for `target` with `options`. It fits the complexity limit of
/// the trade site: the best stat filters stay.
///
/// # Errors
///
/// Returns [`BuildError::InvalidInput`] if no stat filter fits, because no mod raises the
/// weighted stats.
pub(super) fn build_query(
    game: Game,
    target: &QueryTarget<'_>,
    options: &TradeQueryOptions,
) -> Result<Value, BuildError> {
    let (filters, option_complexity) = option_filters(game, options, target.kind);
    let filter_count = options.required_mods.len() + options.blocked_mods.len();
    let mut extra = Map::new();
    if let QueryKind::Unique {
        name, base_type, ..
    } = target.kind
    {
        extra.insert("name".to_owned(), json!(name));
        if let Some(base_type) = base_type {
            extra.insert("type".to_owned(), json!(base_type));
        }
    }
    let mut budget = COMPLEXITY_BUDGET
        - NAME_COMPLEXITY * i64::try_from(extra.len()).unwrap_or(0)
        - option_complexity
        - STAT_COMPLEXITY * i64::try_from(filter_count).unwrap_or(i64::MAX / 8);
    let mut weighted = Vec::new();
    for filter in stat_filters(game, target.weights) {
        if budget < RESERVED_COMPLEXITY {
            break;
        }
        budget -= STAT_COMPLEXITY;
        weighted.push(filter);
    }
    if weighted.is_empty() {
        return Err(BuildError::InvalidInput(
            "couldn't build a search because no available mods improve the weighted stats"
                .to_owned(),
        ));
    }
    let required: Vec<Value> = options.required_mods.iter().map(stat_filter_json).collect();
    let blocked: Vec<Value> = options.blocked_mods.iter().map(stat_filter_json).collect();
    let mut query = json!({
        "filters": filters,
        "status": { "option": options.status.id() },
        "stats": [
            { "type": "weight", "value": { "min": target.min_weight }, "filters": weighted },
            { "type": "and", "filters": required },
            { "type": "not", "filters": blocked },
        ],
    });
    if let Some(query) = query.as_object_mut() {
        query.extend(extra);
    }
    Ok(query)
}

#[cfg(test)]
mod tests;
