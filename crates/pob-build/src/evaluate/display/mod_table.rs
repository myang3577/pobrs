//! Modifier breakdown tables (`CalcBreakdownControl:AddModSection`).

use std::collections::BTreeMap;

use pob_core::Game;
use pob_core::breakdown::{BreakdownEntry, ModMetadata};
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{ModType, SourceTotal, keyword_flag_names, mod_flag_names};
use pob_data_gen::display::NumberFormat;
use pob_data_gen::tree::PassiveTreeData;
use pob_format::localize_number;

use super::breakdown_view::{
    BreakdownCellTooltip, BreakdownCellView, BreakdownColumnView, BreakdownTableView,
    equipped_slot_items, raw_item_title_and_rarity,
};
use super::calcs::TextSpan;
use super::mod_table_tags::format_notes;
use crate::GameData;

/// Options controlling how a modifier list is formatted into a breakdown table.
pub(crate) struct ModTableSpec<'a> {
    /// Optional table heading supplied by the display definition.
    pub(crate) label: Option<&'a str>,
    /// Explicit modifier type from the display query, if any.
    pub(crate) explicit_mod_type: Option<ModType>,
    /// Whether to populate the `Stat` column (multi-stat query or supplied `modList`).
    pub(crate) show_stat_column: bool,
    /// Per-source combined totals for `Source` column hover tooltips.
    pub(crate) source_totals: Option<&'a BTreeMap<String, Vec<SourceTotal>>>,
}

/// Builds an upstream `AddModSection` breakdown table (`Value`, `Stat`, `Skill types`, `Notes`,
/// `Source`, `Source Name`), omitting unpopulated columns.
#[must_use]
pub(crate) fn mod_section_table(
    entries: &[BreakdownEntry],
    spec: &ModTableSpec<'_>,
    doc: &BuildDocument,
    game_data: &GameData,
) -> Option<BreakdownTableView> {
    if entries.is_empty() {
        return None;
    }
    let tree = active_tree(doc, game_data);
    let columns = vec![
        BreakdownColumnView {
            label: "Value".to_owned(),
            right: spec.explicit_mod_type.is_some(),
        },
        BreakdownColumnView {
            label: "Stat".to_owned(),
            right: false,
        },
        BreakdownColumnView {
            label: "Skill types".to_owned(),
            right: false,
        },
        BreakdownColumnView {
            label: "Notes".to_owned(),
            right: false,
        },
        BreakdownColumnView {
            label: "Source".to_owned(),
            right: false,
        },
        BreakdownColumnView {
            label: "Source Name".to_owned(),
            right: false,
        },
    ];
    let rows: Vec<Vec<BreakdownCellView>> = entries
        .iter()
        .map(|entry| build_row(entry, spec, doc, game_data, tree))
        .collect();
    let table = BreakdownTableView::from_rows(spec.label.map(str::to_owned), None, &columns, rows);
    (!table.rows.is_empty()).then_some(table)
}

fn active_tree<'a>(doc: &BuildDocument, game_data: &'a GameData) -> &'a PassiveTreeData {
    doc.specs
        .get(usize::try_from(doc.active_spec.saturating_sub(1)).unwrap_or(0))
        .and_then(|spec| spec.tree_version.as_deref())
        .and_then(|ver| game_data.tree_for_version(Some(ver)).ok())
        .unwrap_or(&game_data.tree)
}

fn plain_cell(text: String, tooltip: Option<BreakdownCellTooltip>) -> BreakdownCellView {
    let spans = if text.is_empty() {
        Vec::new()
    } else {
        vec![TextSpan { text, color: None }]
    };
    BreakdownCellView { spans, tooltip }
}

fn build_row(
    entry: &BreakdownEntry,
    spec: &ModTableSpec<'_>,
    doc: &BuildDocument,
    game_data: &GameData,
    tree: &PassiveTreeData,
) -> Vec<BreakdownCellView> {
    let value_text = if spec.explicit_mod_type.is_some() {
        format_round(entry.value, 2)
    } else {
        format_mod_value(entry.value, entry.mod_type)
    };
    let stat_text = if spec.show_stat_column {
        format_mod_name(&entry.mod_name)
    } else {
        String::new()
    };
    let flags_text = entry
        .meta
        .as_ref()
        .map_or_default(|meta| format_skill_types(game_data.game, meta));
    let notes_text = entry
        .meta
        .as_ref()
        .map_or_default(|meta| format_notes(game_data.game, entry.mod_type, meta, &game_data.data));
    let source_type = entry.source.split(':').next().unwrap_or(&entry.source);
    let source_tooltip = spec
        .source_totals
        .and_then(|totals| totals.get(source_type))
        .filter(|lines| !lines.is_empty())
        .map(|lines| format_source_tooltip(source_type, lines));
    let source_name_cell = resolve_source_name(source_type, &entry.source, doc, game_data, tree);
    vec![
        plain_cell(value_text, None),
        plain_cell(stat_text, None),
        plain_cell(flags_text, None),
        plain_cell(notes_text, None),
        plain_cell(source_type.to_owned(), source_tooltip),
        source_name_cell,
    ]
}

fn format_source_tooltip(source_type: &str, totals: &[SourceTotal]) -> BreakdownCellTooltip {
    let mut lines = Vec::with_capacity(totals.len() + 1);
    lines.push(format!("Total from {source_type}:"));
    for item in totals {
        let value = format_mod_value(item.total, item.mod_type);
        let line = match &item.mod_name {
            Some(name) => format!("{value} {}", format_mod_name(name)),
            None => value,
        };
        lines.push(line);
    }
    BreakdownCellTooltip::Lines { lines }
}

fn resolve_source_name(
    source_type: &str,
    full_source: &str,
    doc: &BuildDocument,
    game_data: &GameData,
    tree: &PassiveTreeData,
) -> BreakdownCellView {
    let rest = full_source
        .strip_prefix(source_type)
        .and_then(|s| s.strip_prefix(':'));
    match source_type {
        "Item" => resolve_item_source(rest, doc),
        "Tree" => resolve_tree_source(rest, doc, tree),
        "Skill" => {
            let name = rest.map_or_default(|id| {
                game_data
                    .data
                    .skill_by_id(id)
                    .map_or_else(|| id.to_owned(), |skill| skill.name.clone())
            });
            plain_cell(name, None)
        }
        "Pantheon" | "Spectre" | "Custom" | "Many Sources" | "Quest" | "Rune" => {
            plain_cell(rest.unwrap_or_default().to_owned(), None)
        }
        _ => plain_cell(String::new(), None),
    }
}

fn item_cell_view(item_id: u32, raw_text: &str, fallback: &str) -> BreakdownCellView {
    let (name, _, color) = raw_item_title_and_rarity(raw_text);
    let display = if name.is_empty() {
        fallback.to_owned()
    } else {
        name
    };
    BreakdownCellView {
        spans: vec![TextSpan {
            text: display,
            color,
        }],
        tooltip: Some(BreakdownCellTooltip::Item { item_id }),
    }
}

fn find_item_by_name<'a>(
    name: &str,
    doc: &'a BuildDocument,
) -> Option<&'a pob_core::build_xml::RawItem> {
    let matches = |raw: &&pob_core::build_xml::RawItem| {
        let (full, title, _) = raw_item_title_and_rarity(&raw.text);
        full == name || title == name
    };
    let equipped = equipped_slot_items(doc);
    equipped
        .values()
        .filter_map(|&id| doc.items.iter().find(|item| item.id == id))
        .find(|item| matches(item))
        .or_else(|| doc.items.iter().find(matches))
}

fn resolve_item_source(rest: Option<&str>, doc: &BuildDocument) -> BreakdownCellView {
    let Some(rest) = rest else {
        return plain_cell(String::new(), None);
    };
    let mut parts = rest.splitn(2, ':');
    let first = parts.next().unwrap_or_default();
    let fallback = parts.next().unwrap_or(first);
    if let Ok(item_id) = first.parse::<u32>()
        && let Some(raw) = doc.items.iter().find(|item| item.id == item_id)
    {
        return item_cell_view(item_id, &raw.text, fallback);
    }
    if let Some(raw) = find_item_by_name(rest, doc) {
        return item_cell_view(raw.id, &raw.text, rest);
    }
    plain_cell(fallback.to_owned(), None)
}

fn find_tree_node_by_name<'a>(
    name: &str,
    doc: &BuildDocument,
    tree: &'a PassiveTreeData,
) -> Option<&'a pob_data_gen::tree::TreeNode> {
    let active_nodes = doc
        .specs
        .get(usize::try_from(doc.active_spec.saturating_sub(1)).unwrap_or(0))
        .or_else(|| doc.specs.first())
        .map_or_default(|spec| spec.nodes.as_slice());
    active_nodes
        .iter()
        .filter_map(|&id| tree.node(id))
        .find(|node| node.name == name && node.group_id.is_some())
        .or_else(|| {
            tree.nodes
                .iter()
                .find(|node| node.name == name && node.group_id.is_some())
        })
        .or_else(|| tree.nodes.iter().find(|node| node.name == name))
}

fn resolve_tree_source(
    rest: Option<&str>,
    doc: &BuildDocument,
    tree: &PassiveTreeData,
) -> BreakdownCellView {
    let Some(rest) = rest else {
        return plain_cell(String::new(), None);
    };
    let node = rest
        .parse::<u32>()
        .ok()
        .and_then(|node_id| tree.node(node_id))
        .or_else(|| find_tree_node_by_name(rest, doc, tree));
    if let Some(node) = node {
        let tooltip = node
            .group_id
            .map(|_| BreakdownCellTooltip::PassiveNode { node_id: node.id });
        return plain_cell(node.name.clone(), tooltip);
    }
    plain_cell(rest.to_owned(), None)
}

/// Inserts spaces at camelCase and letter-digit boundaries (`CalcBreakdownControl:FormatModName`).
#[must_use]
pub(crate) fn format_mod_name(mod_name: &str) -> String {
    let chars: Vec<char> = mod_name.chars().collect();
    let mut out = String::with_capacity(mod_name.len() + 4);
    for (idx, &ch) in chars.iter().enumerate() {
        out.push(ch);
        let Some(&next) = chars.get(idx + 1) else {
            continue;
        };
        let lower_or_digit_then_upper =
            (ch.is_ascii_lowercase() || ch.is_ascii_digit()) && next.is_ascii_uppercase();
        let colon_after_lower_or_digit_then_upper = ch == ':'
            && idx > 0
            && (chars[idx - 1].is_ascii_lowercase() || chars[idx - 1].is_ascii_digit())
            && next.is_ascii_uppercase();
        let lower_then_digit = ch.is_ascii_lowercase() && next.is_ascii_digit();
        if lower_or_digit_then_upper || colon_after_lower_or_digit_then_upper || lower_then_digit {
            out.push(' ');
        }
    }
    out
}

/// Formats a numeric value using Lua `%g`-style trimmed precision.
pub(super) fn format_general(value: f64) -> String {
    let rounded = (value * 10_000.0).round() / 10_000.0;
    let normalized = if rounded == 0.0 { 0.0 } else { rounded };
    localize_number(&normalized.to_string())
}

/// Formats a numeric value rounded to `places` decimals without trailing zeros (`formatRound`).
fn format_round(value: f64, places: usize) -> String {
    let scale = 10_f64.powi(i32::try_from(places).unwrap_or(0));
    let rounded = (value * scale).round() / scale;
    let normalized = if rounded == 0.0 { 0.0 } else { rounded };
    NumberFormat::try_from(format!(".{places}f")).map_or_else(
        |_| localize_number(&normalized.to_string()),
        |format| format.format(normalized, true),
    )
}

/// Formats a modifier value to convey its type (`CalcBreakdownControl:FormatModValue`).
#[must_use]
pub(crate) fn format_mod_value(value: f64, mod_type: ModType) -> String {
    match mod_type {
        ModType::Base => {
            let formatted = format_general(value.abs());
            let sign = if value < 0.0 { "-" } else { "+" };
            format!("{sign}{formatted} base")
        }
        ModType::Inc => {
            if value >= 0.0 {
                format!("{}% increased", format_general(value))
            } else {
                format!("{}% reduced", format_general(-value))
            }
        }
        ModType::More => {
            if value >= 0.0 {
                format!("{}% more", format_general(value))
            } else {
                format!("{}% less", format_general(-value))
            }
        }
        ModType::Override => format!("Override: {}", format_general(value)),
        ModType::Flag => {
            if value == 0.0 {
                "False".to_owned()
            } else {
                "True".to_owned()
            }
        }
        ModType::Max | ModType::Min | ModType::List => format_general(value),
    }
}

pub(super) fn format_mod_base(mod_type: ModType, base: f64) -> String {
    let abs = format_general(base.abs());
    if mod_type == ModType::Base {
        format!("+{abs}")
    } else {
        format!("{abs}%")
    }
}

fn format_skill_types(game: Game, meta: &ModMetadata) -> String {
    let mut names: Vec<&str> = Vec::new();
    let mod_flags = mod_flag_names(game, meta.flags.bits());
    if let Some(ref text) = mod_flags {
        names.extend(text.split(','));
    }
    let kw_flags = keyword_flag_names(meta.keyword_flags.bits());
    if let Some(ref text) = kw_flags {
        names.extend(text.split(','));
    }
    names.sort_unstable();
    names.join(", ")
}
