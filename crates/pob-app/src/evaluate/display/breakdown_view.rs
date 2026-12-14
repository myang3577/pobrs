//! A breakdown of the Calcs tab in colored text (`CalcBreakdownControl.lua`).

use std::collections::HashMap;

use pob_core::breakdown::{BreakdownTable, CalcBreakdown};
use pob_core::build_xml::BuildDocument;
use serde::Serialize;

use super::calcs::TextSpan;

/// A breakdown of the Calcs tab.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BreakdownView {
    /// Text lines.
    pub lines: Vec<Vec<TextSpan>>,
    /// Tables.
    pub tables: Vec<BreakdownTableView>,
    /// Radius of an area, in tenths of a metre, for a picture of the area.
    pub radius: Option<f64>,
}

/// Column header metadata of a breakdown table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BreakdownColumnView {
    /// Column header text.
    pub label: String,
    /// Whether numeric cells in this column right-align (`col.right`).
    pub right: bool,
}

/// Hover interaction anchored to a breakdown table cell (`CalcBreakdownControl:621-653`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BreakdownCellTooltip {
    /// Text lines, such as `Total from <Source>:` breakdown summaries.
    Lines {
        /// Lines to display in order.
        lines: Vec<String>,
    },
    /// Equipped or build item card tooltip (`AddItemTooltip`).
    Item {
        /// Item ID in the active build (`doc.items`).
        item_id: u32,
    },
    /// Passive tree mini-preview centered on a passive node (`nodeViewer`).
    PassiveNode {
        /// Passive node ID in the active tree.
        node_id: u32,
    },
}

/// One cell of a breakdown table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BreakdownCellView {
    /// Colored text spans. Empty for an unpopulated cell.
    pub spans: Vec<TextSpan>,
    /// Optional hover tooltip or passive preview.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tooltip: Option<BreakdownCellTooltip>,
}

/// A table of a breakdown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BreakdownTableView {
    /// Header.
    pub label: Option<String>,
    /// Text under the table.
    pub footer: Option<String>,
    /// Populated columns with alignment flags.
    pub columns: Vec<BreakdownColumnView>,
    /// Cells of each row, aligned with [`Self::columns`].
    pub rows: Vec<Vec<BreakdownCellView>>,
}

impl BreakdownTableView {
    /// Builds a table view, dropping any column where no row supplies text
    /// (`CalcBreakdownControl.lua:110-127`).
    #[must_use]
    pub(super) fn from_rows(
        label: Option<String>,
        footer: Option<String>,
        columns: &[BreakdownColumnView],
        rows: Vec<Vec<BreakdownCellView>>,
    ) -> Self {
        let kept: Vec<usize> = (0..columns.len())
            .filter(|&col| {
                rows.iter()
                    .any(|row| row.get(col).is_some_and(|cell| !cell.spans.is_empty()))
            })
            .collect();
        let columns = kept.iter().map(|&col| columns[col].clone()).collect();
        let rows = rows
            .into_iter()
            .map(|row| {
                kept.iter()
                    .map(|&col| {
                        row.get(col).cloned().unwrap_or(BreakdownCellView {
                            spans: Vec::new(),
                            tooltip: None,
                        })
                    })
                    .collect()
            })
            .collect();
        Self {
            label,
            footer,
            columns,
            rows,
        }
    }
}

impl BreakdownView {
    /// Converts a calculated breakdown into colored spans, pruned tables, and item tooltips.
    #[must_use]
    pub(crate) fn from_breakdown(breakdown: &CalcBreakdown, doc: &BuildDocument) -> Self {
        let slot_items = equipped_slot_items(doc);
        let item_names = item_id_by_name(doc);
        Self {
            lines: breakdown.lines.iter().map(|line| spans(line)).collect(),
            tables: breakdown
                .tables
                .iter()
                .map(|tbl| table_view(tbl, &slot_items, &item_names))
                .collect(),
            radius: breakdown.radius.filter(|radius| radius.is_finite()),
        }
    }
}

/// Active item set slot name -> item ID lookup.
pub(super) fn equipped_slot_items(doc: &BuildDocument) -> HashMap<String, u32> {
    let set = doc
        .item_sets
        .iter()
        .find(|set| set.id == doc.active_item_set)
        .or_else(|| doc.item_sets.first());
    let Some(set) = set else {
        return HashMap::new();
    };
    set.slots
        .iter()
        .filter(|slot| slot.item_id != 0)
        .map(|slot| (slot.name.clone(), slot.item_id))
        .collect()
}

/// Plain item display name -> item ID lookup for requirement tables.
fn item_id_by_name(doc: &BuildDocument) -> HashMap<String, u32> {
    doc.items
        .iter()
        .filter_map(|item| {
            let (name, _) = raw_item_name_and_rarity(&item.text);
            (!name.is_empty()).then_some((name, item.id))
        })
        .collect()
}

fn is_item_metadata_line(line: &str) -> bool {
    line.contains(": ") || line.ends_with(':') || line == "Unidentified"
}

fn rarity_color_name(rarity: Option<String>, foil_unique: bool) -> Option<String> {
    rarity.and_then(|r| match r.as_str() {
        "UNIQUE" if foil_unique => Some("RELIC".to_owned()),
        "NORMAL" | "MAGIC" | "RARE" | "UNIQUE" | "RELIC" => Some(r),
        _ => None,
    })
}

fn max_title_lines(rarity: Option<&str>, unidentified: bool) -> usize {
    if !unidentified && matches!(rarity, Some("RARE" | "UNIQUE" | "RELIC")) {
        2
    } else {
        1
    }
}

fn collect_title_lines<'a>(
    lines: &[&'a str],
    unidentified: bool,
) -> (Vec<&'a str>, Option<String>) {
    let mut rarity: Option<String> = None;
    let mut title_lines: Vec<&'a str> = Vec::new();
    for &line in lines {
        if let Some(rest) = line.strip_prefix("Rarity:") {
            rarity = Some(rest.trim().to_ascii_uppercase());
            continue;
        }
        if title_lines.is_empty() && line.starts_with("Item Class:") {
            continue;
        }
        if line.starts_with("--------") || (!title_lines.is_empty() && is_item_metadata_line(line))
        {
            break;
        }
        title_lines.push(line);
        if title_lines.len() >= max_title_lines(rarity.as_deref(), unidentified) {
            break;
        }
    }
    (title_lines, rarity)
}

/// Extracts the display name, first title line, and upstream rarity color from raw item text
/// (`Classes/Item.lua:474-488`). Only identified `RARE`, `UNIQUE`, and `RELIC` items have two
/// title lines (`title, base`).
pub(super) fn raw_item_title_and_rarity(text: &str) -> (String, String, Option<String>) {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let unidentified = lines.contains(&"Unidentified");
    let foil_unique = lines.iter().any(|line| line.contains("Foil Unique"));
    let (title_lines, rarity) = collect_title_lines(&lines, unidentified);
    let first_line = title_lines.first().copied().unwrap_or_default().to_owned();
    let name = match title_lines.as_slice() {
        [first, second] => format!("{first}, {second}"),
        [first] => (*first).to_owned(),
        _ => String::new(),
    };
    (name, first_line, rarity_color_name(rarity, foil_unique))
}

/// Extracts the display name and upstream rarity color name from raw item text.
pub(super) fn raw_item_name_and_rarity(text: &str) -> (String, Option<String>) {
    let (name, _, color) = raw_item_title_and_rarity(text);
    (name, color)
}

fn table_view(
    table: &BreakdownTable,
    slot_items: &HashMap<String, u32>,
    item_names: &HashMap<String, u32>,
) -> BreakdownTableView {
    let columns: Vec<BreakdownColumnView> = table
        .columns
        .iter()
        .enumerate()
        .map(|(index, label)| BreakdownColumnView {
            label: label.clone(),
            right: table.right_columns.contains(&index),
        })
        .collect();
    let name_col = table
        .columns
        .iter()
        .position(|col| col == "Name" || col == "Source Name");
    let source_col = table.columns.iter().position(|col| col == "Source");
    let rows: Vec<Vec<BreakdownCellView>> = table
        .rows
        .iter()
        .enumerate()
        .map(|(row_idx, row)| {
            let slot_item_id = table
                .row_slots
                .get(row_idx)
                .and_then(|slot| slot.as_deref())
                .and_then(|slot| slot_items.get(slot).copied());
            let is_item_req = source_col
                .and_then(|col| row.get(col))
                .is_some_and(|src| src == "Item");
            row.iter()
                .enumerate()
                .map(|(col_idx, cell)| {
                    let cell_spans = spans(cell);
                    let tooltip = if name_col == Some(col_idx) {
                        slot_item_id
                            .or_else(|| {
                                is_item_req.then(|| {
                                    let plain: String =
                                        cell_spans.iter().map(|span| span.text.as_str()).collect();
                                    item_names.get(&plain).copied()
                                })?
                            })
                            .map(|item_id| BreakdownCellTooltip::Item { item_id })
                    } else {
                        None
                    };
                    BreakdownCellView {
                        spans: cell_spans,
                        tooltip,
                    }
                })
                .collect()
        })
        .collect();
    BreakdownTableView::from_rows(table.label.clone(), table.footer.clone(), &columns, rows)
}

/// Names of the colors of `colorCodes` (`Data/Global.lua`), by their hex code. Where some names
/// have one code, the name is the one that the breakdowns mean.
const COLOR_NAMES: &[(&str, &str)] = &[
    ("C8C8C8", "NORMAL"),
    ("8888FF", "MAGIC"),
    ("FFFF77", "RARE"),
    ("AF6025", "UNIQUE"),
    ("1AA29B", "GEM"),
    ("AA9E82", "CURRENCY"),
    ("5CF0BB", "CUSTOM"),
    ("88FFFF", "ES"),
    ("F05050", "UNSUPPORTED"),
    ("7F7F7F", "DISABLED"),
    ("FF9922", "RAGE"),
    ("80A080", "TIP"),
    ("B97123", "FIRE"),
    ("3F6DB3", "COLD"),
    ("ADAA47", "LIGHTNING"),
    ("D02090", "CHAOS"),
    ("33FF77", "EVASION"),
    ("DD0022", "NEGATIVE"),
    ("E05030", "LIFE"),
    ("70FF70", "DEXTERITY"),
    ("7070FF", "MANA"),
];

/// The color of an escape: `^0` to `^9`, or `^x` and a hex code. `None` is the normal color.
fn color(escape: &str) -> Option<String> {
    match escape {
        "8" | "9" => Some("DISABLED".to_owned()),
        hex if hex.len() == 7 => COLOR_NAMES
            .iter()
            .find(|(code, _)| code.eq_ignore_ascii_case(&hex[1..]))
            .map(|(_, name)| (*name).to_owned()),
        _ => None,
    }
}

/// The spans of a text with color escapes.
pub(super) fn spans(text: &str) -> Vec<TextSpan> {
    let mut result: Vec<TextSpan> = Vec::new();
    let mut current: Option<String> = None;
    let mut parts = text.split('^');
    let mut push = |text: &str, color: &Option<String>| {
        if !text.is_empty() {
            result.push(TextSpan {
                text: text.to_owned(),
                color: color.clone(),
            });
        }
    };
    push(parts.next().unwrap_or_default(), &current);
    for part in parts {
        let length = match part.as_bytes().first() {
            Some(b'x') if part.len() >= 7 => 7,
            Some(digit) if digit.is_ascii_digit() => 1,
            _ => 0,
        };
        if length == 0 {
            push(&format!("^{part}"), &current);
            continue;
        }
        current = color(&part[..length]);
        push(&part[length..], &current);
    }
    result
}

#[cfg(test)]
mod tests {
    use pob_core::breakdown::BreakdownTable;

    use super::{BreakdownCellView, BreakdownColumnView, BreakdownTableView, spans, table_view};
    use std::collections::HashMap;

    #[test]
    fn color_escapes_make_spans() {
        let line = spans("4747 ^xE05030Life ^7(0 remaining) ^8(used pool)");
        let parts: Vec<_> = line
            .iter()
            .map(|span| (span.text.as_str(), span.color.as_deref()))
            .collect();
        assert_eq!(
            parts,
            [
                ("4747 ", None),
                ("Life ", Some("LIFE")),
                ("(0 remaining) ", None),
                ("(used pool)", Some("DISABLED")),
            ]
        );
    }

    #[test]
    fn empty_columns_are_omitted_and_right_alignment_preserved() {
        let mut raw = BreakdownTable::new(&["Base", "Inc/red", "More/less", "Total"]);
        raw.right_columns = vec![0, 3];
        raw.rows.push(vec![
            "100".to_owned(),
            String::new(),
            " x 1.20".to_owned(),
            "120.00".to_owned(),
        ]);
        let view = table_view(&raw, &HashMap::new(), &HashMap::new());
        assert_eq!(
            view.columns,
            vec![
                BreakdownColumnView {
                    label: "Base".to_owned(),
                    right: true,
                },
                BreakdownColumnView {
                    label: "More/less".to_owned(),
                    right: false,
                },
                BreakdownColumnView {
                    label: "Total".to_owned(),
                    right: true,
                },
            ]
        );
        assert_eq!(view.rows[0].len(), 3);
        let _ = BreakdownTableView::from_rows(
            None,
            None,
            &[BreakdownColumnView {
                label: "A".to_owned(),
                right: false,
            }],
            vec![vec![BreakdownCellView {
                spans: Vec::new(),
                tooltip: None,
            }]],
        );
    }
}
