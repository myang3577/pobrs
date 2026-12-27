//! The list of the trade stats that a mod line of an item can have, in a compact form.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::api::TradeSiteCategory;

/// The categories whose entries are not mod lines of an item: the sums of the site (`pseudo`, which
/// the export has in a list of its own), the mercenaries, the challenges, the options of a fossil,
/// the support of a gem, the names of hidden mods, and the Crucible tree.
const NOT_MOD_LINES: [&str; 7] = [
    "pseudo",
    "mercenary",
    "ultimatum",
    "delve",
    "imbued",
    "veiled",
    "crucible",
];

/// The trade stats that have the same types.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct TradeStatGroup {
    /// The types, which are the first part of the trade stat ID, such as `explicit`.
    pub(crate) types: Vec<String>,
    /// The other part of the ID, such as `stat_3299347043`, and the text of each stat.
    pub(crate) stats: Vec<(String, String)>,
}

/// Groups the stats of the trade site by their types: most stats have more than one type, with the
/// same text.
pub(super) fn group_stats(categories: &[TradeSiteCategory]) -> Result<Vec<TradeStatGroup>, String> {
    let mut types_of: BTreeMap<(&str, &str), BTreeSet<&str>> = BTreeMap::new();
    for category in categories {
        if NOT_MOD_LINES.contains(&category.id.as_str()) {
            continue;
        }
        for entry in &category.entries {
            let stat = entry
                .id
                .strip_prefix(category.id.as_str())
                .and_then(|rest| rest.strip_prefix('.'))
                .ok_or_else(|| {
                    format!("trade stat {} is not in category {}", entry.id, category.id)
                })?;
            types_of
                .entry((stat, &entry.text))
                .or_default()
                .insert(&category.id);
        }
    }
    let mut groups: BTreeMap<BTreeSet<&str>, Vec<(String, String)>> = BTreeMap::new();
    for ((stat, text), types) in types_of {
        groups
            .entry(types)
            .or_default()
            .push((stat.to_owned(), text.to_owned()));
    }
    Ok(groups
        .into_iter()
        .map(|(types, stats)| TradeStatGroup {
            types: types.into_iter().map(str::to_owned).collect(),
            stats,
        })
        .collect())
}
