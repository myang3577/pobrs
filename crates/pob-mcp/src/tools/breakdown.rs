//! The breakdown of a calculated stat: how pobrs calculated it and which modifiers add to it.

use pob_build::{BreakdownCellView, BreakdownTableView, CellBreakdownView, TextSpan};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{NumberFormat, SessionRead, ToolError, ToolResult, Tools, require_calculated};

/// The arguments of `get_breakdown`.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct BreakdownParams {
    /// ID of the session, for example `w1`.
    pub(crate) session: String,
    /// The stat: the `breakdown` of a stat of `get_summary`, for example `Life` or
    /// `Minion.Life`.
    pub(crate) stat: String,
}

/// The breakdown of a stat.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Breakdown {
    /// The stat.
    pub(crate) stat: String,
    /// Name of the stat.
    pub(crate) label: String,
    /// Parts of the breakdown.
    pub(crate) parts: Vec<BreakdownPart>,
    /// The separators of the numbers in the text of the answer.
    pub(crate) number_format: NumberFormat,
}

/// A part of a breakdown.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct BreakdownPart {
    /// Header of the part.
    pub(crate) label: Option<String>,
    /// Lines of the calculation.
    pub(crate) lines: Vec<String>,
    /// Tables of the calculation and of the modifiers.
    pub(crate) tables: Vec<BreakdownTable>,
}

/// A table of a breakdown.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct BreakdownTable {
    /// Header of the table.
    pub(crate) label: Option<String>,
    /// Column headers.
    pub(crate) columns: Vec<String>,
    /// Cell texts of each row, in column order.
    pub(crate) rows: Vec<Vec<String>>,
    /// Text under the table.
    pub(crate) footer: Option<String>,
}

impl Tools {
    /// The breakdown of the stat `stat` of the build of the session `id`.
    pub(crate) fn get_breakdown(&self, id: &str, stat: &str) -> ToolResult<SessionRead<Breakdown>> {
        self.read_view(id, |session, view| {
            require_calculated(&view)?;
            let breakdown = session.sidebar_breakdown(stat)?.ok_or_else(|| {
                ToolError::Invalid(format!(
                    "the build has no breakdown of `{stat}`: the sidebar of pobrs shows none for \
                     it. The `breakdown` of a stat of `get_summary` is a `stat` that this tool \
                     takes"
                ))
            })?;
            Ok(breakdown_of(stat, breakdown, self.number_format.clone()))
        })
    }
}

fn breakdown_of(
    stat: &str,
    breakdown: CellBreakdownView,
    number_format: NumberFormat,
) -> Breakdown {
    let parts = breakdown
        .parts
        .into_iter()
        .map(|part| {
            let (lines, mut tables) = part.breakdown.map_or_default(|view| {
                let lines = view.lines.iter().map(|spans| text(spans)).collect();
                let tables: Vec<_> = view.tables.into_iter().map(table).collect();
                (lines, tables)
            });
            tables.extend(part.mod_table.map(table));
            BreakdownPart {
                label: part.label,
                lines,
                tables,
            }
        })
        .collect();
    Breakdown {
        stat: stat.to_owned(),
        label: breakdown.label,
        parts,
        number_format,
    }
}

fn table(table: BreakdownTableView) -> BreakdownTable {
    BreakdownTable {
        label: table.label,
        columns: table
            .columns
            .into_iter()
            .map(|column| column.label)
            .collect(),
        rows: table
            .rows
            .iter()
            .map(|row| {
                row.iter()
                    .map(|cell: &BreakdownCellView| text(&cell.spans))
                    .collect()
            })
            .collect(),
        footer: table.footer,
    }
}

/// The text of colored spans, without the colors.
fn text(spans: &[TextSpan]) -> String {
    spans.iter().map(|span| span.text.as_str()).collect()
}
