//! Stat-total aggregation for allocated Atlas passive nodes.
//!
//! Ordering rule:
//! - Aggregated stat lines in [`AtlasStatTotals::stats`] are sorted **alphabetically** (ASCII
//!   case-insensitive on the rendered text, with exact lexicographical text as tie-breaker).
//! - Allocated keystones in [`AtlasStatTotals::keystones`] are listed separately and sorted
//!   **alphabetically** by name (ASCII case-insensitive, with `node_id` as tie-breaker).

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

use pob_data_gen::tree::atlas::AtlasMaster;
use pob_data_gen::tree::{AtlasTreeData, NodeKind};

use super::super::AtlasLoadout;
use super::{AtlasNodeStats, is_root, node_stats};

/// One aggregated stat line in [`AtlasStatTotals`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtlasStatLine {
    /// Rendered stat line: summed values when merged, or ` (×N)` appended when identical lines
    /// without values are merged.
    pub text: String,
    /// Number of allocated stat lines merged into this entry (`1` if unique).
    pub count: usize,
}

/// One allocated Atlas keystone listed separately from aggregated stat totals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtlasKeystone {
    /// Keystone node ID.
    pub node_id: u32,
    /// Keystone display name.
    pub name: String,
    /// Raw stat lines of the keystone.
    pub stats: Vec<String>,
}

/// Aggregated stat lines for one tree of an Atlas (the main tree or a mechanic sub-tree).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtlasTreeStatTotals {
    /// Start node ID of the tree.
    pub root: u32,
    /// Sub-tree table ID (for example `"Breach"`), or `None` for the main tree.
    pub subtree_id: Option<String>,
    /// Sub-tree display name (for example `"Atziri's Temple"`), or `None` for the main tree.
    pub name: Option<String>,
    /// Aggregated stat lines from allocated nodes belonging to this tree, sorted alphabetically.
    pub stats: Vec<AtlasStatLine>,
}

/// One selected `PoE 2` Atlas Master keystone listed under its Master in [`AtlasMasterTotals`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtlasMasterKeystoneTotal {
    /// Keystone table ID (for example `"DoryaniKeystone1"`).
    pub id: String,
    /// Keystone display name (for example `"Stitch the Flesh"`).
    pub name: String,
    /// Keystone row (`1..=4`).
    pub row: u32,
    /// Raw stat lines of the keystone.
    pub stats: Vec<String>,
}

/// The active `PoE 2` Atlas Master, its picked keystones, and their aggregated stat lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtlasMasterTotals {
    /// Master table ID (for example `"Doryani"`).
    pub master_id: String,
    /// Master display name (for example `"Doryani"`).
    pub master_name: String,
    /// Selected keystones of this Master, sorted alphabetically by name (then `id`).
    pub keystones: Vec<AtlasMasterKeystoneTotal>,
    /// Aggregated stat lines from the selected Master keystones, sorted alphabetically.
    pub stats: Vec<AtlasStatLine>,
}

/// Aggregated stat totals and allocated keystones for an Atlas loadout.
///
/// Both `stats` and `keystones` use deterministic alphabetical ordering (ASCII case-insensitive,
/// with exact text / `node_id` tie-breaking).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AtlasStatTotals {
    /// Aggregated non-keystone stat lines across all allocated nodes and the picked keystones
    /// of the active Master, sorted alphabetically.
    pub stats: Vec<AtlasStatLine>,
    /// Allocated non-choice tree keystones, listed separately and sorted alphabetically by name.
    pub keystones: Vec<AtlasKeystone>,
    /// Aggregated stat lines grouped by tree in `data.roots()` order (main tree first, then
    /// mechanic sub-trees).
    pub by_tree: Vec<AtlasTreeStatTotals>,
    /// The active `PoE 2` Atlas Master, or `None` when it has no picked keystones or no Master is
    /// active.
    pub master: Option<AtlasMasterTotals>,
}

/// Exact decimal number extracted from a stat line (`mantissa * 10^-decimals`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StatNumber {
    mantissa: i128,
    decimals: u32,
    explicit_plus: bool,
}

/// Stat line split into literal text and the summable values between the literals.
struct ParsedStatLine<'a> {
    original: &'a str,
    /// Text around the values; numbers that are not values stay in the text.
    literals: Vec<String>,
    numbers: Vec<StatNumber>,
}

/// Computes aggregated stat totals and allocated keystones for `loadout` against `data`.
///
/// Allocated choice nodes contribute the same lines as [`AtlasNodeStats::display_lines`] of their
/// chosen effect; unchosen choice nodes contribute no lines. Of the `PoE 2` Atlas Masters, only the
/// active one counts in [`AtlasStatTotals::stats`]. Only numbers that end with `%` or start with
/// `+` are values. Lines that are equal after replacing each value with a placeholder are merged:
/// their values are summed in exact decimal arithmetic. Other numbers (tiers, levels, ranges,
/// counts) stay part of the line, so `Tier 1-15` and `(Tier 16+)` are never summed. A merged group
/// without values shows the line once with ` (×N)`.
#[must_use]
pub fn stat_totals(data: &AtlasTreeData, loadout: &AtlasLoadout) -> AtlasStatTotals {
    let mut keystones = Vec::new();
    let mut raw_lines: Vec<String> = Vec::new();
    let mut lines_by_root: HashMap<u32, Vec<String>> = HashMap::new();

    for &node_id in &loadout.nodes {
        if is_root(data, node_id) || data.is_decorative_mastery(node_id) {
            continue;
        }
        let Some(node) = data.tree.node(node_id) else {
            continue;
        };
        if node.kind == NodeKind::Mastery {
            continue;
        }
        if node.kind == NodeKind::Keystone && node.variants.is_empty() {
            keystones.push(AtlasKeystone {
                node_id: node.id,
                name: node.name.clone(),
                stats: node.stats.clone(),
            });
            continue;
        }
        match node_stats(data, loadout, node_id) {
            Some(stats @ (AtlasNodeStats::Standard { .. } | AtlasNodeStats::Chosen { .. })) => {
                let lines = stats.display_lines();
                if let Some(root) = data.root_of(node_id) {
                    lines_by_root.entry(root).or_default().extend(lines.clone());
                }
                raw_lines.extend(lines);
            }
            Some(AtlasNodeStats::Unchosen { .. }) | None => {}
        }
    }

    let master = loadout
        .active_master
        .as_deref()
        .and_then(|id| data.master(id))
        .and_then(|master| collect_master_totals(master, loadout, &mut raw_lines));
    let stats = aggregate_and_sort_lines(&raw_lines);
    let by_tree = data
        .roots()
        .into_iter()
        .map(|root| {
            let tree_lines = lines_by_root.remove(&root.start_node).unwrap_or_default();
            AtlasTreeStatTotals {
                root: root.start_node,
                subtree_id: root.subtree.map(|subtree| subtree.id.clone()),
                name: root.subtree.map(|subtree| subtree.name.clone()),
                stats: aggregate_and_sort_lines(&tree_lines),
            }
        })
        .collect();
    keystones.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
            .then_with(|| a.node_id.cmp(&b.node_id))
    });

    AtlasStatTotals {
        stats,
        keystones,
        by_tree,
        master,
    }
}

/// The totals of `master`, or `None` when `loadout` picks none of its keystones.
fn collect_master_totals(
    master: &AtlasMaster,
    loadout: &AtlasLoadout,
    all_raw_lines: &mut Vec<String>,
) -> Option<AtlasMasterTotals> {
    let mut keystones = Vec::new();
    let mut master_raw_lines = Vec::new();
    for keystone in &master.keystones {
        if !loadout.master_keystones.contains(&keystone.id) {
            continue;
        }
        master_raw_lines.extend(keystone.stats.iter().cloned());
        all_raw_lines.extend(keystone.stats.iter().cloned());
        keystones.push(AtlasMasterKeystoneTotal {
            id: keystone.id.clone(),
            name: keystone.name.clone(),
            row: keystone.row,
            stats: keystone.stats.clone(),
        });
    }
    if keystones.is_empty() {
        return None;
    }
    keystones.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });
    Some(AtlasMasterTotals {
        master_id: master.id.clone(),
        master_name: master.name.clone(),
        keystones,
        stats: aggregate_and_sort_lines(&master_raw_lines),
    })
}

fn aggregate_and_sort_lines(lines: &[String]) -> Vec<AtlasStatLine> {
    let mut stats = aggregate_stat_lines(lines);
    stats.sort_by(|a, b| {
        a.text
            .to_ascii_lowercase()
            .cmp(&b.text.to_ascii_lowercase())
            .then_with(|| a.text.cmp(&b.text))
    });
    stats
}

fn aggregate_stat_lines(lines: &[String]) -> Vec<AtlasStatLine> {
    let mut groups: BTreeMap<Vec<String>, Vec<ParsedStatLine<'_>>> = BTreeMap::new();
    for line in lines {
        let parsed = parse_stat_line(line);
        groups
            .entry(parsed.literals.clone())
            .or_default()
            .push(parsed);
    }

    let mut out = Vec::with_capacity(groups.len());
    for (literals, group) in groups {
        if let Some(merged) = merge_group(&literals, &group) {
            out.push(merged);
        } else {
            for entry in group {
                out.push(AtlasStatLine {
                    text: entry.original.to_owned(),
                    count: 1,
                });
            }
        }
    }
    out
}

fn merge_group(literals: &[String], group: &[ParsedStatLine<'_>]) -> Option<AtlasStatLine> {
    let first = group.first()?;
    if group.len() == 1 {
        return Some(AtlasStatLine {
            text: first.original.to_owned(),
            count: 1,
        });
    }
    // Lines of one group share their literals, so they have the same number of values.
    let num_count = first.numbers.len();
    if num_count == 0 {
        return Some(AtlasStatLine {
            text: format!("{} (×{})", first.original, group.len()),
            count: group.len(),
        });
    }

    let mut text = String::new();
    for (slot, literal) in literals.iter().enumerate().take(num_count) {
        text.push_str(literal);
        let summed = sum_column(group, slot)?;
        format_number(&mut text, summed);
    }
    text.push_str(&literals[num_count]);
    Some(AtlasStatLine {
        text,
        count: group.len(),
    })
}

fn sum_column(group: &[ParsedStatLine<'_>], slot: usize) -> Option<StatNumber> {
    let max_decimals = group
        .iter()
        .map(|entry| entry.numbers[slot].decimals)
        .max()
        .unwrap_or(0);
    let explicit_plus = group.iter().any(|entry| entry.numbers[slot].explicit_plus);

    let mut total: i128 = 0;
    for entry in group {
        let number = entry.numbers[slot];
        let factor = 10_i128.checked_pow(max_decimals - number.decimals)?;
        let scaled = number.mantissa.checked_mul(factor)?;
        total = total.checked_add(scaled)?;
    }

    Some(StatNumber {
        mantissa: total,
        decimals: max_decimals,
        explicit_plus,
    })
}

fn format_number(out: &mut String, number: StatNumber) {
    if number.mantissa > 0 && number.explicit_plus {
        out.push('+');
    } else if number.mantissa < 0 {
        out.push('-');
    }
    let abs = number.mantissa.unsigned_abs();
    if number.decimals == 0 {
        let _ = write!(out, "{abs}");
        return;
    }
    let scale = 10_u128.pow(number.decimals);
    let whole = abs / scale;
    let frac = abs % scale;
    if frac == 0 {
        let _ = write!(out, "{whole}");
        return;
    }
    let width = number.decimals as usize;
    let frac_str = format!("{frac:0width$}");
    let trimmed = frac_str.trim_end_matches('0');
    let _ = write!(out, "{whole}.{trimmed}");
}

/// Splits a stat line into literal segments around its values: numbers that end with `%` or start
/// with `+`. Other numbers stay in the literal segments.
///
/// A leading `+` or `-` is treated as part of a number only when immediately followed by an ASCII
/// digit and not immediately preceded by an ASCII digit or `.` (so ranges like `Tier 1-15` keep
/// `-` as a literal separator and suffixes like `Tier 14+` keep `+` as a literal suffix).
fn parse_stat_line(line: &str) -> ParsedStatLine<'_> {
    let bytes = line.as_bytes();
    let mut literals = Vec::new();
    let mut numbers = Vec::new();
    let mut cursor = 0;
    let mut i = 0;

    while i < bytes.len() {
        let Some((end, number)) = try_parse_number(line, i) else {
            i += 1;
            continue;
        };
        if !number.explicit_plus && bytes.get(end) != Some(&b'%') {
            i = end;
            continue;
        }
        literals.push(line[cursor..i].to_owned());
        numbers.push(number);
        cursor = end;
        i = end;
    }
    literals.push(line[cursor..].to_owned());

    ParsedStatLine {
        original: line,
        literals,
        numbers,
    }
}

fn parse_sign(bytes: &[u8], start: usize) -> Option<(usize, bool, bool)> {
    if matches!(bytes[start], b'+' | b'-') {
        let prev_is_num_char =
            start > 0 && (bytes[start - 1].is_ascii_digit() || bytes[start - 1] == b'.');
        let next_is_digit = bytes.get(start + 1).is_some_and(u8::is_ascii_digit);
        if prev_is_num_char || !next_is_digit {
            return None;
        }
        return Some((start + 1, bytes[start] == b'-', bytes[start] == b'+'));
    }
    bytes[start]
        .is_ascii_digit()
        .then_some((start, false, false))
}

fn scan_digits(bytes: &[u8], mut pos: usize) -> usize {
    while pos < bytes.len() && bytes[pos].is_ascii_digit() {
        pos += 1;
    }
    pos
}

fn try_parse_number(line: &str, start: usize) -> Option<(usize, StatNumber)> {
    let bytes = line.as_bytes();
    let (int_start, negative, explicit_plus) = parse_sign(bytes, start)?;
    let mut pos = scan_digits(bytes, int_start);
    let int_part = &line[int_start..pos];

    let mut frac_part = "";
    if bytes.get(pos) == Some(&b'.') && bytes.get(pos + 1).is_some_and(u8::is_ascii_digit) {
        let frac_start = pos + 1;
        pos = scan_digits(bytes, frac_start);
        frac_part = &line[frac_start..pos];
    }

    let decimals = u32::try_from(frac_part.len()).ok()?;
    let mut mantissa: i128 = 0;
    for byte in int_part.bytes().chain(frac_part.bytes()) {
        mantissa = mantissa
            .checked_mul(10)?
            .checked_add(i128::from(byte - b'0'))?;
    }
    if negative {
        mantissa = mantissa.checked_neg()?;
    }

    Some((
        pos,
        StatNumber {
            mantissa,
            decimals,
            explicit_plus,
        },
    ))
}
