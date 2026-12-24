//! The column of each panel. A panel keeps its column while the same panels show, so that a click
//! on a tile moves no panel.

use std::collections::HashMap;

use gpui::{Pixels, px};

use super::Group;
use crate::tabs::config::subject::Subject;

/// Gap between the panels.
pub(in crate::tabs::config) const GAP: f32 = 12.;
/// Least width of a panel.
const PANEL_WIDTH: f32 = 400.;
/// The most columns of panels.
const MOST_COLUMNS: usize = 3;
/// Width of the panels before the first measure.
const UNMEASURED_WIDTH: f32 = 828.;
/// The heights that the packing expects: a panel without content, a line of tiles, a row of an
/// option, a heading, and the groups of custom modifiers.
const PANEL_HEIGHT: usize = 60;
const TILE_HEIGHT: usize = 67;
const ROW_HEIGHT: usize = 38;
const HEADING_HEIGHT: usize = 28;
const CUSTOM_HEIGHT: usize = 200;

/// The columns of the panels, and the panels that they are for.
pub(in crate::tabs::config) struct Columns {
    width: Pixels,
    count: usize,
    column: HashMap<Subject, usize>,
}

impl Default for Columns {
    fn default() -> Self {
        Self {
            width: px(UNMEASURED_WIDTH),
            count: 0,
            column: HashMap::new(),
        }
    }
}

/// The number of tiles beside each other in a panel.
pub(in crate::tabs::config) const TILES: usize = 2;

fn expected_height(group: &Group) -> usize {
    if group.subject == Subject::CustomModifiers {
        return CUSTOM_HEIGHT;
    }
    let blocks = group.blocks.iter().map(|block| {
        usize::from(block.heading.is_some()) * HEADING_HEIGHT
            + block.tiles.len().div_ceil(TILES) * TILE_HEIGHT
            + block.rows.len() * ROW_HEIGHT
    });
    PANEL_HEIGHT + blocks.sum::<usize>()
}

impl Columns {
    /// Sets the width of all panels. Returns whether it changed.
    pub(in crate::tabs::config) fn set_width(&mut self, width: Pixels) -> bool {
        let changed = (self.width - width).abs() > px(0.5);
        self.width = width;
        changed
    }

    fn fitting(&self) -> usize {
        (1..=MOST_COLUMNS)
            .rev()
            .find(|count| {
                let gaps = GAP * f32::from(u8::try_from(count - 1).unwrap_or(0));
                let panels = PANEL_WIDTH * f32::from(u8::try_from(*count).unwrap_or(1));
                self.width >= px(panels + gaps)
            })
            .unwrap_or(1)
    }

    /// The indices of `groups` in each column. A new set of panels goes to the shortest column,
    /// one panel after the other.
    pub(in crate::tabs::config) fn place(&mut self, groups: &[Group]) -> Vec<Vec<usize>> {
        let count = self.fitting();
        let same = self.count == count
            && self.column.len() == groups.len()
            && groups
                .iter()
                .all(|group| self.column.contains_key(&group.subject));
        if !same {
            let mut heights = vec![0; count];
            self.count = count;
            self.column = groups
                .iter()
                .map(|group| {
                    let column = (0..count)
                        .min_by_key(|column| heights[*column])
                        .unwrap_or(0);
                    heights[column] += expected_height(group);
                    (group.subject, column)
                })
                .collect();
        }
        let mut columns = vec![Vec::new(); count];
        for (index, group) in groups.iter().enumerate() {
            columns[self.column[&group.subject]].push(index);
        }
        columns
    }
}

#[cfg(test)]
mod tests {
    use gpui::px;

    use super::{Columns, Group, Subject};

    fn groups(subjects: &[Subject]) -> Vec<Group> {
        subjects
            .iter()
            .map(|subject| Group {
                subject: *subject,
                blocks: Vec::new(),
            })
            .collect()
    }

    #[test]
    fn the_width_gives_one_to_three_columns() {
        let groups = groups(&[Subject::Charges, Subject::Buffs, Subject::Enemy]);
        for (width, count) in [(500., 1), (828., 2), (1200., 2), (1300., 3), (2400., 3)] {
            let mut columns = Columns::default();
            columns.set_width(px(width));
            assert_eq!(columns.place(&groups).len(), count, "{width}");
        }
    }

    #[test]
    fn panels_keep_their_column_while_the_same_panels_show() {
        let mut columns = Columns::default();
        let shown = groups(&[Subject::Charges, Subject::Buffs, Subject::CustomModifiers]);
        assert_eq!(columns.place(&shown), [vec![0, 2], vec![1]]);
        let mut grown = groups(&[Subject::Charges, Subject::Buffs, Subject::CustomModifiers]);
        grown[0].blocks = (0..20)
            .map(|index| super::super::Block {
                heading: Some(index.to_string()),
                tiles: Vec::new(),
                rows: Vec::new(),
            })
            .collect();
        assert_eq!(columns.place(&grown), [vec![0, 2], vec![1]]);
        let other = &grown[..2];
        assert_eq!(columns.place(other), [vec![0], vec![1]]);
        assert_eq!(columns.place(&grown), [vec![0], vec![1, 2]]);
    }
}
