//! The rows of the Compare Power Report: their names, values, and order
//! (`ComparePowerReportListControl`).

use std::cmp::Ordering;

use pob_build::{ComparePowerCategory, ComparePowerRow};

use super::number::signed_change;
use crate::BuildView;

/// A column of the report that a click on its header sorts by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerColumn {
    /// The kind of the change.
    Category,
    /// The change of the stat.
    Impact,
    /// The points that a passive node needs.
    Points,
    /// The change per point.
    PerPoint,
}

/// How the report shows the stat: its value in the active build, its scale, and whether less is
/// better.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PowerStatFormat {
    /// The stat of the active build.
    pub before: f64,
    /// Factor from a change of the stat to the change that shows.
    pub scale: f64,
    /// Whether a decrease is an improvement.
    pub lower_is_better: bool,
}

/// Points of a row without points, which sorts last.
const NO_POINTS: f64 = 99_999.0;

/// The name of a category, as upstream shows it.
#[must_use]
pub const fn category_label(category: ComparePowerCategory) -> &'static str {
    match category {
        ComparePowerCategory::Config => "Config",
        ComparePowerCategory::Item => "Item",
        ComparePowerCategory::SkillGem => "Skill gem",
        ComparePowerCategory::SupportGem => "Support gem",
        ComparePowerCategory::Tree => "Tree",
    }
}

/// The output name of a power stat. `MinionLife` of the list is `Minion.Life` in the output.
fn output_key(stat: &str) -> String {
    stat.strip_prefix("Minion")
        .map_or_else(|| stat.to_owned(), |rest| format!("Minion.{rest}"))
}

/// The value, the scale, and the direction of `stat` from the sidebar row of the active build.
#[must_use]
pub fn power_stat_format(primary: &BuildView, stat: &str) -> PowerStatFormat {
    let key = output_key(stat);
    let minion = primary.sidebar.minion.as_deref().unwrap_or_default();
    let row = primary
        .sidebar
        .player
        .iter()
        .chain(minion)
        .flatten()
        .find(|row| row.key == key);
    PowerStatFormat {
        before: primary.stats.get(&key).copied().unwrap_or(0.0),
        scale: row.map_or(1.0, |row| row.scale),
        lower_is_better: row.is_some_and(|row| row.lower_is_better),
    }
}

/// The change of the row, for example `+1,234 (+4.3%)`. Empty when it rounds to 0.
#[must_use]
pub fn impact_text(row: &ComparePowerRow, format: PowerStatFormat) -> String {
    let PowerStatFormat { before, scale, .. } = format;
    signed_change((before + row.impact) * scale, before * scale)
        .map_or_else(String::new, |change| change.text)
}

/// The change per point, without a percentage.
#[must_use]
pub fn per_point_text(row: &ComparePowerRow, format: PowerStatFormat) -> String {
    row.per_point
        .and_then(|per_point| signed_change(per_point * format.scale, 0.0))
        .map_or_else(String::new, |change| change.text)
}

/// Whether the change of the row is an improvement.
#[must_use]
pub fn is_better(row: &ComparePowerRow, format: PowerStatFormat) -> bool {
    if format.lower_is_better {
        row.impact < 0.0
    } else {
        row.impact > 0.0
    }
}

fn by_size(left: &ComparePowerRow, right: &ComparePowerRow) -> Ordering {
    right.impact.abs().total_cmp(&left.impact.abs())
}

fn points(row: &ComparePowerRow) -> f64 {
    row.points.map_or(NO_POINTS, f64::from)
}

fn order(column: PowerColumn, left: &ComparePowerRow, right: &ComparePowerRow) -> Ordering {
    match column {
        PowerColumn::Category => category_label(left.category)
            .cmp(category_label(right.category))
            .then_with(|| by_size(left, right)),
        PowerColumn::Points => points(left)
            .total_cmp(&points(right))
            .then_with(|| by_size(left, right)),
        PowerColumn::PerPoint => {
            let per_point = |row: &ComparePowerRow| row.per_point.unwrap_or(-NO_POINTS);
            per_point(right).total_cmp(&per_point(left))
        }
        PowerColumn::Impact => right.impact.total_cmp(&left.impact),
    }
}

/// The rows whose change shows, sorted by `column`, as a click on its header sorts them.
#[must_use]
pub fn shown_rows(
    rows: &[ComparePowerRow],
    format: PowerStatFormat,
    column: PowerColumn,
) -> Vec<ComparePowerRow> {
    let mut shown: Vec<ComparePowerRow> = rows
        .iter()
        .filter(|row| !impact_text(row, format).is_empty())
        .cloned()
        .collect();
    shown.sort_by(|left, right| order(column, left, right));
    shown
}

#[cfg(test)]
mod tests {
    use pob_build::{ComparePowerCategory, ComparePowerRow};

    use super::{PowerColumn, PowerStatFormat, impact_text, per_point_text, shown_rows};

    fn row(category: ComparePowerCategory, name: &str, impact: f64) -> ComparePowerRow {
        ComparePowerRow {
            category,
            name: name.to_owned(),
            impact,
            percent: 0.0,
            points: None,
            per_point: None,
            node_id: None,
            item_id: None,
            rarity: None,
        }
    }

    const LIFE: PowerStatFormat = PowerStatFormat {
        before: 400.0,
        scale: 1.0,
        lower_is_better: false,
    };

    fn names(rows: &[ComparePowerRow]) -> Vec<&str> {
        rows.iter().map(|row| row.name.as_str()).collect()
    }

    #[test]
    fn a_row_shows_its_change_and_its_change_per_point() {
        let mut node = row(ComparePowerCategory::Tree, "Node", 20.0);
        node.per_point = Some(10.0);
        assert_eq!(impact_text(&node, LIFE), "+20 (+5%)");
        assert_eq!(per_point_text(&node, LIFE), "+10");
        assert_eq!(
            impact_text(&row(ComparePowerCategory::Item, "Ring", 0.001), LIFE),
            ""
        );
    }

    #[test]
    fn the_rows_sort_by_the_clicked_column_and_hide_unchanged_rows() {
        let mut tree = row(ComparePowerCategory::Tree, "Node", 10.0);
        tree.points = Some(3);
        tree.per_point = Some(10.0 / 3.0);
        let mut near = row(ComparePowerCategory::Tree, "Near", 5.0);
        near.points = Some(1);
        near.per_point = Some(5.0);
        let rows = [
            row(ComparePowerCategory::Item, "Ring", -30.0),
            tree,
            near,
            row(ComparePowerCategory::Config, "Boss", 0.0),
            row(ComparePowerCategory::SkillGem, "Arc", 40.0),
        ];
        assert_eq!(
            names(&shown_rows(&rows, LIFE, PowerColumn::Impact)),
            ["Arc", "Node", "Near", "Ring"]
        );
        assert_eq!(
            names(&shown_rows(&rows, LIFE, PowerColumn::Category)),
            ["Ring", "Arc", "Node", "Near"]
        );
        assert_eq!(
            names(&shown_rows(&rows, LIFE, PowerColumn::Points)),
            ["Near", "Node", "Arc", "Ring"]
        );
        assert_eq!(
            names(&shown_rows(&rows, LIFE, PowerColumn::PerPoint)),
            ["Near", "Node", "Ring", "Arc"]
        );
    }
}
