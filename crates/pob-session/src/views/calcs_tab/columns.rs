//! Placement of the cards of a subject of the Calcs tab in columns.

use pob_build::CalcSectionView;

/// Least width in pixels of a column of cards.
const MIN_COLUMN_WIDTH: f32 = 270.0;
/// Most columns of cards. More columns put the related cards far apart.
const MAX_COLUMNS: u16 = 3;
/// The height of the heading of a card part, in rows.
const HEADING_ROWS: usize = 2;

/// How many columns of cards with `gap` pixels between them fit in `width` pixels: 1 to 3.
#[must_use]
pub fn column_count(width: f32, gap: f32) -> usize {
    let fits = |columns: u16| {
        let columns = f32::from(columns);
        columns.mul_add(MIN_COLUMN_WIDTH, (columns - 1.0) * gap) <= width
    };
    let count = (2..=MAX_COLUMNS).rev().find(|&columns| fits(columns));
    usize::from(count.unwrap_or(1))
}

/// The height of the card of `section`, in rows. `collapsed` tells whether a part with a
/// sub-section id is collapsed. The first part hides the parts after it.
#[must_use]
pub fn card_rows(section: &CalcSectionView, collapsed: impl Fn(&str) -> bool) -> usize {
    let first_collapsed = section
        .sub_sections
        .first()
        .is_some_and(|sub| collapsed(&sub.id));
    if first_collapsed {
        return HEADING_ROWS;
    }
    section
        .sub_sections
        .iter()
        .map(|sub| {
            let rows = if collapsed(&sub.id) {
                0
            } else {
                sub.rows.len()
            };
            HEADING_ROWS + rows
        })
        .sum()
}

/// Puts cards with the heights `rows` in `columns` columns: each card goes to the shortest column,
/// in order. Gives the card indices of each column.
#[must_use]
pub fn balanced_columns(rows: &[usize], columns: usize) -> Vec<Vec<usize>> {
    let columns = columns.clamp(1, rows.len().max(1));
    let mut placed = vec![Vec::new(); columns];
    let mut heights = vec![0; columns];
    for (card, rows) in rows.iter().enumerate() {
        let shortest = (0..columns).min_by_key(|&column| heights[column]);
        let column = shortest.unwrap_or(0);
        heights[column] += rows;
        placed[column].push(card);
    }
    placed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_to_three_columns_fit_the_width() {
        assert_eq!(column_count(0.0, 12.0), 1);
        assert_eq!(column_count(551.0, 12.0), 1);
        assert_eq!(column_count(552.0, 12.0), 2);
        assert_eq!(column_count(834.0, 12.0), 3);
        assert_eq!(column_count(3000.0, 12.0), 3);
    }

    #[test]
    fn a_card_goes_to_the_shortest_column() {
        assert_eq!(
            balanced_columns(&[10, 3, 8, 5], 2),
            [vec![0, 3], vec![1, 2]]
        );
        assert_eq!(balanced_columns(&[10], 3), [[0]], "no empty column");
        assert_eq!(balanced_columns(&[], 2), [[0_usize; 0]]);
    }
}
