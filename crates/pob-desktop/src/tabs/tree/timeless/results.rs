//! Result row label and hover tooltip formatting for Timeless Jewel seed searches.

use pob_build::{
    TimelessModOption, TimelessSeedMatch, TimelessSeedSearchRequest, TimelessSocketOption,
};
use rustc_hash::{FxHashMap, FxHashSet};

use super::search_list::lua_text;

const SHOWN_COLUMNS: usize = 7;

/// Column mod ID order for result rows: desired filters first, then non-suppressed fallback
/// filters.
#[must_use]
pub(crate) fn search_order(request: &TimelessSeedSearchRequest) -> Vec<String> {
    let mut order: Vec<String> = request.filters.iter().map(|f| f.mod_id.clone()).collect();
    let seen: FxHashSet<&str> = request
        .filters
        .iter()
        .map(|f| f.mod_id.as_str())
        .chain(request.unweighted_desired_ids.iter().map(String::as_str))
        .collect();
    for fallback in &request.fallback_filters {
        if !seen.contains(fallback.mod_id.as_str()) {
            order.push(fallback.mod_id.clone());
        }
    }
    order
}

/// Formats one result row label (`"1234:  3  0  1.25"` with `"..."` when `order.len() > 7`).
#[must_use]
pub(crate) fn result_label(seed_match: &TimelessSeedMatch, order: &[String]) -> String {
    let mut sums: FxHashMap<&str, f64> = FxHashMap::default();
    for m in &seed_match.matches {
        *sums.entry(m.mod_id.as_str()).or_insert(0.0) += m.weight;
    }
    let mut parts = Vec::with_capacity(order.len().min(SHOWN_COLUMNS) + 2);
    parts.push(format!("{}:", seed_match.seed));
    for id in order.iter().take(SHOWN_COLUMNS) {
        let sum = sums.get(id.as_str()).copied().unwrap_or(0.0);
        let rounded = (sum * 100.0).round() / 100.0;
        parts.push(pob_format::localize_number(&lua_text(rounded)));
    }
    if order.len() > SHOWN_COLUMNS {
        parts.push("...".to_owned());
    }
    parts.join("  ")
}

fn tooltip_header_lines(
    jewel_name: &str,
    socket: Option<&TimelessSocketOption>,
    socket_jewel: bool,
    seed: u32,
    is_added: bool,
) -> Vec<String> {
    if is_added {
        return vec![format!(
            "{jewel_name} {seed} was successfully added to your build."
        )];
    }
    let mut lines = vec!["Double click to add this jewel to your build.".to_owned()];
    if let Some(socket) = socket.filter(|_| socket_jewel) {
        if socket.allocated {
            lines.push(format!("It will be socketed into {}.", socket.label));
        } else {
            lines.push(
                "That jewel socket is not allocated, so the jewel will only be added to your items."
                    .to_owned(),
            );
        }
    }
    lines
}

fn mod_display_name(by_id: &FxHashMap<&str, &TimelessModOption>, id: &str) -> String {
    by_id.get(id).map_or_else(
        || id.to_owned(),
        |m| {
            if m.stat_lines.is_empty() {
                m.name.clone()
            } else {
                m.stat_lines.join(" + ")
            }
        },
    )
}

/// Formats the multiline hover tooltip of a result row.
#[must_use]
pub(crate) fn result_tooltip(
    jewel_name: &str,
    socket: Option<&TimelessSocketOption>,
    socket_jewel: bool,
    seed_match: &TimelessSeedMatch,
    order: &[String],
    mods: &[TimelessModOption],
    is_added: bool,
) -> String {
    let mut lines =
        tooltip_header_lines(jewel_name, socket, socket_jewel, seed_match.seed, is_added);
    let by_id: FxHashMap<&str, &TimelessModOption> =
        mods.iter().map(|m| (m.id.as_str(), m)).collect();
    let mut node_lines: Vec<String> = Vec::new();
    for id in order {
        let matching: Vec<&str> = seed_match
            .matches
            .iter()
            .filter(|m| &m.mod_id == id)
            .map(|m| m.original_name.as_str())
            .collect();
        if matching.is_empty() {
            continue;
        }
        node_lines.push(format!("        {}:", mod_display_name(&by_id, id)));
        for orig in matching {
            node_lines.push(format!("                {orig}"));
        }
    }
    if !node_lines.is_empty() {
        lines.push("Node List:".to_owned());
        lines.extend(node_lines);
    }
    if seed_match.total_score > 0.0 {
        lines.push(format!(
            "Combined Node Weight: {}",
            pob_format::localize_number(&lua_text(seed_match.total_score))
        ));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use pob_build::{TimelessMatchedNode, TimelessModOption, TimelessSeedMatch};

    use super::{result_label, result_tooltip};

    #[test]
    fn formats_result_labels_and_tooltips() {
        let seed_match = TimelessSeedMatch {
            seed: 10500,
            total_score: 3.0,
            matched_count: 1,
            matches: vec![TimelessMatchedNode {
                node_id: 1,
                original_name: "Beef".to_owned(),
                allocated: true,
                mod_id: "karui_dd".to_owned(),
                mod_name: "Double Damage".to_owned(),
                stat_lines: vec!["5% chance to deal Double Damage".to_owned()],
                is_replacement: false,
                weight: 3.0,
            }],
        };
        let order = vec!["karui_dd".to_owned(), "other".to_owned()];
        assert_eq!(result_label(&seed_match, &order), "10500:  3  0");

        let mods = vec![TimelessModOption {
            id: "karui_dd".to_owned(),
            name: "Double Damage".to_owned(),
            stat_lines: vec!["5% chance to deal Double Damage".to_owned()],
            is_replacement: false,
            has_one_weight: true,
        }];
        let tip = result_tooltip(
            "Lethal Pride",
            None,
            false,
            &seed_match,
            &order,
            &mods,
            false,
        );
        assert!(tip.contains("Double click to add this jewel to your build."));
        assert!(tip.contains("5% chance to deal Double Damage:"));
        assert!(tip.contains("Beef"));
        assert!(tip.contains("Combined Node Weight: 3"));
    }
}
