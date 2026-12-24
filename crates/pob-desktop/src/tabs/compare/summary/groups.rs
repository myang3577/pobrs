//! The stats of the Stats view by subject, and the largest changes of them.

use pob_session::views::DeltaDirection;
use pob_session::views::compare::summary::SummaryRow;

use crate::sidebar::groups::StatGroup;

/// The rows of one group. The main stat of the group is the first one.
#[derive(Debug, PartialEq)]
pub(super) struct StatGroupRows<'a> {
    pub(super) group: StatGroup,
    pub(super) has_main: bool,
    pub(super) rows: Vec<&'a SummaryRow>,
}

/// Whether the builds differ in `row`. A row without a numeric value has only its texts.
fn differs(row: &SummaryRow) -> bool {
    row.change.is_some() || row.primary_text != row.compared_text
}

/// `rows` by group. Without `all`, only the rows that differ. A group without rows is left out.
pub(super) fn group_rows<'a>(rows: &[&'a SummaryRow], all: bool) -> Vec<StatGroupRows<'a>> {
    StatGroup::ALL
        .into_iter()
        .map(|group| {
            let mut rows: Vec<&SummaryRow> = rows
                .iter()
                .copied()
                .filter(|row| StatGroup::of(&row.key) == group && (all || differs(row)))
                .collect();
            let keys: Vec<&str> = rows.iter().map(|row| row.key.as_str()).collect();
            let main = group.main_position(&keys);
            if let Some(main) = main {
                let row = rows.remove(main);
                rows.insert(0, row);
            }
            StatGroupRows {
                group,
                has_main: main.is_some(),
                rows,
            }
        })
        .filter(|group| !group.rows.is_empty())
        .collect()
}

/// The `count` largest changes of `direction`. Stats of one group that move together, such as every
/// DPS value after one more passive, have the same size: only the first of them shows. Each change
/// from or to 0 shows. A change from 0 has no size, so it comes after the others. The main stat of
/// a group comes before the others of its size.
pub(super) fn largest<'a>(
    rows: &[&'a SummaryRow],
    direction: DeltaDirection,
    count: usize,
) -> Vec<&'a SummaryRow> {
    let size = |row: &SummaryRow| (row.change_size * 10.).round();
    let mut changes: Vec<&SummaryRow> = group_rows(rows, false)
        .into_iter()
        .flat_map(|group| group.rows)
        .filter(|row| {
            row.change
                .as_ref()
                .is_some_and(|change| change.direction == direction)
        })
        .collect();
    changes.sort_by(|left, right| {
        let by_size = size(right).total_cmp(&size(left));
        left.is_from_zero.cmp(&right.is_from_zero).then(by_size)
    });
    let is_same = |left: &SummaryRow, right: &SummaryRow| {
        !(left.is_zero_in_one || right.is_zero_in_one)
            && StatGroup::of(&left.key) == StatGroup::of(&right.key)
            && size(left).total_cmp(&size(right)).is_eq()
    };
    let mut shown: Vec<&SummaryRow> = Vec::new();
    for row in changes {
        if shown.len() == count {
            break;
        }
        if !shown.iter().any(|other| is_same(other, row)) {
            shown.push(row);
        }
    }
    shown
}

#[cfg(test)]
mod tests {
    use pob_session::views::DeltaDirection;
    use pob_session::views::compare::summary::{StatChange, SummaryRow};

    use super::{group_rows, largest};
    use crate::sidebar::groups::StatGroup;

    /// A stat that changed by `size` percent: a gain above 0, a loss below 0.
    fn row(key: &str, size: f64) -> SummaryRow {
        let direction = if size > 0. {
            DeltaDirection::Positive
        } else {
            DeltaDirection::Negative
        };
        SummaryRow {
            key: key.to_owned(),
            label: key.to_owned(),
            color: None,
            primary_text: "1".to_owned(),
            compared_text: "1".to_owned(),
            change: (size != 0.).then(|| StatChange {
                text: size.to_string(),
                direction,
            }),
            change_size: size.abs(),
            is_zero_in_one: false,
            is_from_zero: false,
        }
    }

    fn lost(key: &str) -> SummaryRow {
        SummaryRow {
            is_zero_in_one: true,
            ..row(key, -100.)
        }
    }

    fn keys<'a>(rows: &[&'a SummaryRow]) -> Vec<&'a str> {
        rows.iter().map(|row| row.key.as_str()).collect()
    }

    #[test]
    fn a_group_shows_its_differences_with_the_main_stat_first() {
        let rows = [
            row("Speed", 5.),
            row("CritChance", 0.),
            row("CombinedDPS", 5.),
            row("Life", 0.),
        ];
        let rows: Vec<&SummaryRow> = rows.iter().collect();
        let changed = group_rows(&rows, false);
        assert_eq!(changed.len(), 1, "a group without a difference is left out");
        assert_eq!(changed[0].group, StatGroup::Damage);
        assert!(changed[0].has_main);
        assert_eq!(keys(&changed[0].rows), ["CombinedDPS", "Speed"]);

        let all = group_rows(&rows, true);
        assert_eq!(keys(&all[0].rows), ["CombinedDPS", "Speed", "CritChance"]);
        assert_eq!(keys(&all[1].rows), ["Life"]);
        assert!(!all[1].has_main);
    }

    #[test]
    fn the_largest_changes_show_stats_that_move_together_once() {
        let rows = [
            row("TotalDPS", 5.42),
            row("CombinedDPS", 5.41),
            row("TotalEHP", 5.42),
            row("Life", -20.),
            row("Mana", 30.),
        ];
        let rows: Vec<&SummaryRow> = rows.iter().collect();
        let gains = largest(&rows, DeltaDirection::Positive, 4);
        assert_eq!(keys(&gains), ["Mana", "CombinedDPS", "TotalEHP"]);
        assert_eq!(keys(&largest(&rows, DeltaDirection::Positive, 1)), ["Mana"]);
        assert_eq!(keys(&largest(&rows, DeltaDirection::Negative, 4)), ["Life"]);
    }

    #[test]
    fn the_largest_changes_show_each_lost_stat() {
        let rows = [lost("Evasion"), lost("Armour"), row("Life", -20.)];
        let rows: Vec<&SummaryRow> = rows.iter().collect();
        assert_eq!(
            keys(&largest(&rows, DeltaDirection::Negative, 4)),
            ["Evasion", "Armour", "Life"]
        );
    }

    #[test]
    fn a_gain_from_zero_comes_after_the_measured_gains() {
        let new = SummaryRow {
            is_zero_in_one: true,
            is_from_zero: true,
            ..row("BleedDPS", 100.)
        };
        let rows = [new, row("Life", 3.), row("CombinedDPS", 20.)];
        let rows: Vec<&SummaryRow> = rows.iter().collect();
        assert_eq!(
            keys(&largest(&rows, DeltaDirection::Positive, 4)),
            ["CombinedDPS", "Life", "BleedDPS"]
        );
    }
}
