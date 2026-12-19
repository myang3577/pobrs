//! Pure search-list parsing, row weight editing, and ascendancy outcome rewriting for the
//! Timeless Jewel Finder.

use pob_build::{TimelessModFilter, TimelessModOption};
use rustc_hash::{FxHashMap, FxHashSet};

/// Minimum weight slider value that represents `"required"`.
pub(crate) const REQUIRED_SLIDER: f64 = 500.0;
/// Numeric sentinel sent to backend `min_weight` when a node is marked `"required"`.
pub(crate) const REQUIRED_SCORE: f64 = 0.001;

/// Weight slider triple (`primary`, `secondary`, `minimum`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct NodeWeights {
    pub(crate) primary: f64,
    pub(crate) secondary: f64,
    pub(crate) minimum: f64,
}

impl Default for NodeWeights {
    fn default() -> Self {
        Self {
            primary: 1.0,
            secondary: 1.0,
            minimum: 0.0,
        }
    }
}

/// Whether `id` is an Abyss Reclaimed Malevolence ascendancy outcome mod.
#[must_use]
pub(crate) fn is_ascendancy_outcome(id: &str) -> bool {
    id.strip_prefix("abyss_special_ascendancy_notable_")
        .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
}

/// Whether `mod_opt` supports a secondary stat weight slider.
#[must_use]
pub(crate) fn has_second_stat(mod_opt: &TimelessModOption) -> bool {
    !mod_opt.id.starts_with("total_") && mod_opt.stat_lines.len() > 1
}

/// Parses a Lua-compatible decimal or hexadecimal (`0x...`) number token.
#[must_use]
pub(crate) fn lua_number(token: &str) -> Option<f64> {
    if let Some(hex) = token
        .strip_prefix("0x")
        .or_else(|| token.strip_prefix("0X"))
    {
        if hex.is_empty() || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "Hex integer weights fit safely in f64."
        )]
        return u64::from_str_radix(hex, 16).ok().map(|v| v as f64);
    }
    let val = token.parse::<f64>().ok()?;
    val.is_finite().then_some(val)
}

/// Formats `value` matching Lua `tostring` (`%.14g`, stripping binary float artifacts like
/// `0.30000000000000004`).
#[must_use]
pub(crate) fn lua_text(value: f64) -> String {
    if !value.is_finite() {
        return String::new();
    }
    if value == 0.0 {
        return "0".to_owned();
    }
    let formatted = format!("{value:.13e}");
    let parsed = formatted.parse::<f64>().unwrap_or(value);
    format!("{parsed}")
}

fn tokenize_line(line: &str) -> Vec<&str> {
    line.split(|c: char| c == ',' || c.is_ascii_whitespace())
        .filter(|tok| !tok.is_empty())
        .collect()
}

fn non_empty_lines(text: &str) -> Vec<&str> {
    text.split(['\r', '\n'])
        .filter(|line| !line.is_empty())
        .collect()
}

fn is_single_stat_mod(mod_opt: &TimelessModOption, jewel_type: u8) -> bool {
    if mod_opt.id.starts_with("total_") {
        return false;
    }
    if mod_opt.is_replacement {
        (2..7).contains(&jewel_type)
    } else {
        jewel_type < 7
    }
}

fn column_weight(token: Option<&str>) -> f64 {
    match token {
        Some("required") => 0.0,
        Some(t) => lua_number(t).unwrap_or(REQUIRED_SCORE),
        None => REQUIRED_SCORE,
    }
}

/// Whether `filter` passes validation (finite weights, finite non-negative `min_weight`).
#[must_use]
pub(crate) fn valid_filter(filter: &TimelessModFilter) -> bool {
    filter.weight.is_finite()
        && filter.second_weight.is_finite()
        && filter.min_weight.is_finite()
        && filter.min_weight >= 0.0
}

fn parse_filter_tokens(
    tokens: &[&str],
    mod_opt: &TimelessModOption,
    jewel_type: u8,
) -> (f64, f64, f64) {
    let first = tokens.get(1).copied();
    let second = tokens.get(2).copied();
    let minimum = tokens.get(3).copied();
    let weight = if is_single_stat_mod(mod_opt, jewel_type) {
        first
            .and_then(lua_number)
            .or_else(|| second.and_then(lua_number))
            .unwrap_or(1.0)
    } else {
        column_weight(first)
    };
    let second_weight = column_weight(second);
    let required_min = minimum == Some("required")
        || (minimum.is_none() && (first == Some("required") || second == Some("required")));
    let min_weight = if required_min {
        REQUIRED_SCORE
    } else {
        minimum.and_then(lua_number).unwrap_or(0.0)
    };
    (weight, second_weight, min_weight)
}

fn upsert_filter(
    filters: &mut Vec<TimelessModFilter>,
    positions: &mut FxHashMap<String, usize>,
    id: &str,
    (weight, second_weight, min_weight): (f64, f64, f64),
) {
    if let Some(&idx) = positions.get(id) {
        let prev = &mut filters[idx];
        prev.weight = weight;
        prev.second_weight = second_weight;
        prev.min_weight = prev.min_weight.max(min_weight);
        return;
    }
    positions.insert(id.to_owned(), filters.len());
    filters.push(TimelessModFilter {
        mod_id: id.to_owned(),
        weight,
        second_weight,
        min_weight,
    });
}

/// Parses a `Desired Nodes` or `Fallback Nodes` text buffer into `(filters, unweighted_ids)`.
#[must_use]
pub(crate) fn parse_search_list(
    text: &str,
    mods: &[TimelessModOption],
    jewel_type: u8,
) -> (Vec<TimelessModFilter>, Vec<String>) {
    let by_id: FxHashMap<&str, &TimelessModOption> =
        mods.iter().map(|m| (m.id.as_str(), m)).collect();
    let mut filters: Vec<TimelessModFilter> = Vec::new();
    let mut positions: FxHashMap<String, usize> = FxHashMap::default();
    let mut hidden: Vec<String> = Vec::new();
    let mut hidden_seen: FxHashSet<String> = FxHashSet::default();

    for line in non_empty_lines(text) {
        let tokens = tokenize_line(line);
        let Some(&id) = tokens.first() else {
            continue;
        };
        let Some(mod_opt) = tokens.get(1).and_then(|_| by_id.get(id).copied()) else {
            if hidden_seen.insert(id.to_owned()) {
                hidden.push(id.to_owned());
            }
            continue;
        };
        let weights = parse_filter_tokens(&tokens, mod_opt, jewel_type);
        upsert_filter(&mut filters, &mut positions, id, weights);
    }
    (filters, hidden)
}

/// Formats `filters` back into search-list lines (`id, w1, w2, min`).
#[must_use]
pub(crate) fn format_search_list(filters: &[TimelessModFilter]) -> String {
    filters
        .iter()
        .map(|f| {
            let min = if (f.min_weight - REQUIRED_SCORE).abs() < 1e-9 {
                "required".to_owned()
            } else {
                lua_text(f.min_weight)
            };
            format!(
                "{}, {}, {}, {min}",
                f.mod_id,
                lua_text(f.weight),
                lua_text(f.second_weight)
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn format_weight_columns(weights: NodeWeights) -> [String; 3] {
    let round3 = |v: f64| lua_text((v * 1000.0).round() / 1000.0);
    let min = if weights.minimum >= REQUIRED_SLIDER {
        "required".to_owned()
    } else {
        lua_text(weights.minimum.round())
    };
    [round3(weights.primary), round3(weights.secondary), min]
}

/// Finds the first token row matching `id` in `text`.
#[must_use]
pub(crate) fn row_of(text: &str, id: &str) -> Option<Vec<String>> {
    non_empty_lines(text).into_iter().find_map(|line| {
        let tokens = tokenize_line(line);
        (tokens.first() == Some(&id)).then(|| tokens.into_iter().map(str::to_owned).collect())
    })
}

/// Parses slider weights from a tokenized row, clamping to slider ranges and optionally forcing
/// secondary weight to `0`.
#[must_use]
pub(crate) fn row_weights(row: &[String], forced_secondary: Option<f64>) -> NodeWeights {
    let parse_clamped = |tok: Option<&String>, max: f64| match tok.map(String::as_str) {
        Some("required") => max,
        Some(t) => lua_number(t).unwrap_or(0.0).clamp(0.0, max),
        None => 0.0,
    };
    NodeWeights {
        primary: parse_clamped(row.get(1), 10.0),
        secondary: forced_secondary.unwrap_or_else(|| parse_clamped(row.get(2), 10.0)),
        minimum: parse_clamped(row.get(3), REQUIRED_SLIDER),
    }
}

/// Appends a new row for `id` with `weights` to `text`.
#[must_use]
pub(crate) fn with_added_row(text: &str, id: &str, weights: NodeWeights) -> String {
    let [w1, w2, min] = format_weight_columns(weights);
    let line = format!("{id}, {w1}, {w2}, {min}");
    let mut lines: Vec<String> = non_empty_lines(text)
        .into_iter()
        .map(str::to_owned)
        .collect();
    lines.push(line);
    lines.join("\n")
}

/// Updates every row matching `id` in `text` with `weights`, preserving trailing tokens and
/// unknown lines.
#[must_use]
pub(crate) fn with_node_weights(text: &str, id: &str, weights: NodeWeights) -> String {
    let cols = format_weight_columns(weights);
    let mut out = Vec::new();
    for line in non_empty_lines(text) {
        let tokens = tokenize_line(line);
        if tokens.first() == Some(&id) {
            let mut next = vec![
                id.to_owned(),
                cols[0].clone(),
                cols[1].clone(),
                cols[2].clone(),
            ];
            if tokens.len() > 4 {
                next.extend(tokens[4..].iter().map(|s| (*s).to_owned()));
            }
            out.push(next.join(", "));
        } else {
            out.push(tokens.join(", "));
        }
    }
    out.join("\n")
}

/// Returns the last ascendancy outcome mod ID present in `desired_text`.
#[must_use]
pub(crate) fn ascendancy_outcome(desired_text: &str) -> Option<String> {
    non_empty_lines(desired_text)
        .into_iter()
        .filter_map(|line| {
            let first = tokenize_line(line).into_iter().next()?;
            is_ascendancy_outcome(first).then(|| first.to_owned())
        })
        .next_back()
}

/// Strips existing ascendancy outcome rows from `desired_text` and optionally appends
/// `outcome_id, 1, 0, 1`.
#[must_use]
pub(crate) fn with_ascendancy_outcome(desired_text: &str, outcome_id: Option<&str>) -> String {
    let mut lines: Vec<String> = non_empty_lines(desired_text)
        .into_iter()
        .filter(|line| {
            tokenize_line(line)
                .first()
                .is_none_or(|first| !is_ascendancy_outcome(first))
        })
        .map(str::to_owned)
        .collect();
    if let Some(id) = outcome_id.filter(|id| !id.is_empty()) {
        lines.push(format!("{id}, 1, 0, 1"));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use pob_build::{TimelessModFilter, TimelessModOption};

    use super::{
        NodeWeights, REQUIRED_SCORE, ascendancy_outcome, format_search_list, lua_number, lua_text,
        parse_search_list, row_of, row_weights, valid_filter, with_added_row,
        with_ascendancy_outcome, with_node_weights,
    };

    fn mod_opt(id: &str, name: &str, stats: &[&str], replacement: bool) -> TimelessModOption {
        TimelessModOption {
            id: id.to_owned(),
            name: name.to_owned(),
            stat_lines: stats.iter().map(|s| (*s).to_owned()).collect(),
            is_replacement: replacement,
        }
    }

    #[test]
    fn parses_and_round_trips_search_lists_with_lua_rules() {
        assert_eq!(lua_number("0x10"), Some(16.0));
        assert_eq!(lua_text(0.1 + 0.2), "0.3");
        let mods = vec![
            mod_opt("karui_dd", "Double Damage", &["5% Double Damage"], false),
            mod_opt("vaal_life", "Vaal Life", &["+10 Life", "+5% Life"], true),
        ];
        let text =
            "karui_dd, 2.5, 0, required\r\nvaal_life 0x10, 1.5, 4\nunknown_id\nkarui_dd, 3, 0, 2";
        let (filters, hidden) = parse_search_list(text, &mods, 2);
        assert_eq!(hidden, vec!["unknown_id"]);
        assert_eq!(filters.len(), 2);
        assert!((filters[0].weight - 3.0).abs() < 1e-9);
        // Duplicate keeps stricter min_weight (`2 > 0.001`).
        assert!((filters[0].min_weight - 2.0).abs() < 1e-9);
        assert!((filters[1].weight - 16.0).abs() < 1e-9);
        assert!(valid_filter(&TimelessModFilter {
            mod_id: "x".to_owned(),
            weight: -2.0,
            second_weight: 0.0,
            min_weight: REQUIRED_SCORE,
        }));
        assert!(!valid_filter(&TimelessModFilter {
            mod_id: "x".to_owned(),
            weight: f64::INFINITY,
            second_weight: 0.0,
            min_weight: 0.0,
        }));
        let formatted = format_search_list(&[TimelessModFilter {
            mod_id: "karui_dd".to_owned(),
            weight: 1.5,
            second_weight: 0.0,
            min_weight: REQUIRED_SCORE,
        }]);
        assert_eq!(formatted, "karui_dd, 1.5, 0, required");
    }

    #[test]
    fn updates_rows_weights_and_ascendancy_outcomes() -> Result<(), &'static str> {
        let added = with_added_row(
            "",
            "karui_dd",
            NodeWeights {
                primary: 2.5,
                secondary: 0.0,
                minimum: 500.0,
            },
        );
        assert_eq!(added, "karui_dd, 2.5, 0, required");
        let row = row_of(&added, "karui_dd").ok_or("row")?;
        assert_eq!(row_weights(&row, Some(0.0)).minimum, 500.0);

        let updated = with_node_weights(
            "karui_dd, 1, 0, 0, extra\nother, 2, 0, 0",
            "karui_dd",
            NodeWeights {
                primary: 4.0,
                secondary: 0.0,
                minimum: 10.0,
            },
        );
        assert_eq!(updated, "karui_dd, 4, 0, 10, extra\nother, 2, 0, 0");

        let with_out =
            with_ascendancy_outcome("other, 2, 0, 0", Some("abyss_special_ascendancy_notable_7"));
        assert_eq!(
            ascendancy_outcome(&with_out).as_deref(),
            Some("abyss_special_ascendancy_notable_7")
        );
        assert_eq!(with_ascendancy_outcome(&with_out, None), "other, 2, 0, 0");
        Ok(())
    }
}
