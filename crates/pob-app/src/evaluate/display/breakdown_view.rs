//! A breakdown of the Calcs tab in colored text (`CalcBreakdownControl.lua`).

use pob_core::breakdown::{BreakdownTable, CalcBreakdown};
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

/// A table of a breakdown.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BreakdownTableView {
    /// Header.
    pub label: Option<String>,
    /// Text under the table.
    pub footer: Option<String>,
    /// Column headers.
    pub columns: Vec<String>,
    /// Cells of each row.
    pub rows: Vec<Vec<Vec<TextSpan>>>,
}

impl From<&CalcBreakdown> for BreakdownView {
    fn from(breakdown: &CalcBreakdown) -> Self {
        Self {
            lines: breakdown.lines.iter().map(|line| spans(line)).collect(),
            tables: breakdown.tables.iter().map(table).collect(),
            radius: breakdown.radius.filter(|radius| radius.is_finite()),
        }
    }
}

fn table(table: &BreakdownTable) -> BreakdownTableView {
    BreakdownTableView {
        label: table.label.clone(),
        footer: table.footer.clone(),
        columns: table.columns.clone(),
        rows: table
            .rows
            .iter()
            .map(|row| row.iter().map(|cell| spans(cell)).collect())
            .collect(),
    }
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
    use super::spans;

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
}
