//! Placement of the section cards of the Calcs tab (`CalcsTab.lua:38,226-319,370-375`).

use std::collections::HashMap;

/// Width in pixels of one section column.
pub const COLUMN_WIDTH: f32 = 230.0;
/// Gap in pixels between columns and between stacked cards.
pub const COLUMN_GAP: f32 = 8.0;
/// Left edge of the first column.
const BASE_X: f32 = 4.0;
/// Top of the columns, below the search field.
const BASE_Y: f32 = 30.0;
const DEFAULT_VIEWPORT_WIDTH: f32 = 1200.0;
const DEFAULT_VIEWPORT_HEIGHT: f32 = 800.0;
const FIRST_COLUMN: usize = 1;
const SECOND_COLUMN: usize = 2;
/// Columns 1 to 3 hold group 1. A narrow or portrait view has only these.
const MIN_COLUMNS: usize = 3;
const GROUP2_COLUMN: usize = 4;
const GROUP3_COLUMN: usize = 5;
const FALLBACK_PAD: f32 = 4.0;
const HEADER_HEIGHT: f32 = 22.0;
const ROW_HEIGHT: f32 = 20.0;
const CARD_PAD: f32 = 4.0;

/// A card to place.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutCard {
    /// Id of the card: a section id, or `SkillSelect` for `View Skill Details`.
    pub id: String,
    /// Column group: 1 is offence, 2 is pools, and 3 is defence.
    pub group: u32,
    /// Width in columns (1 or 3).
    pub width: u32,
    /// Measured or estimated height in pixels.
    pub height: f32,
}

/// The place of a card.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CardPlacement {
    /// Left edge in pixels.
    pub x: f32,
    /// Top edge in pixels.
    pub y: f32,
    /// Width in pixels.
    pub width: f32,
}

/// The places of the cards and the size of the area that holds them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CalcsLayout {
    /// Place of each placed card, by id.
    pub positions: HashMap<String, CardPlacement>,
    /// Height in pixels of the area.
    pub total_height: f32,
    /// Width in pixels of the area.
    pub total_width: f32,
}

/// Width in pixels of a section that spans `columns` columns (`width * 230 + 8 * (width - 1)`).
#[must_use]
pub fn section_width_px(columns: u32) -> f32 {
    let columns = small_count(usize::try_from(columns.max(1)).unwrap_or(1));
    columns.mul_add(COLUMN_WIDTH, COLUMN_GAP * (columns - 1.0))
}

/// Estimated height of a card before its first layout measures it.
#[must_use]
pub fn estimate_card_height(header_count: usize, row_count: usize) -> f32 {
    let height =
        small_count(header_count).mul_add(HEADER_HEIGHT, small_count(row_count) * ROW_HEIGHT);
    (height + CARD_PAD).max(HEADER_HEIGHT)
}

/// A count of columns, rows, or headers as pixels math input. Counts are far below `u16::MAX`.
fn small_count(count: usize) -> f32 {
    u16::try_from(count).map_or(f32::from(u16::MAX), f32::from)
}

struct LayoutState {
    column_y: Vec<f32>,
    positions: HashMap<String, CardPlacement>,
    max_y: f32,
}

impl LayoutState {
    fn column_y(&self, column: usize) -> f32 {
        self.column_y.get(column).copied().unwrap_or(BASE_Y)
    }

    fn set_column_y(&mut self, column: usize, y: f32) {
        if self.column_y.len() <= column {
            self.column_y.resize(column + 1, BASE_Y);
        }
        self.column_y[column] = y;
    }

    fn top_of_primary_columns(&self) -> f32 {
        self.column_y(FIRST_COLUMN)
            .max(self.column_y(SECOND_COLUMN))
            .max(self.column_y(MIN_COLUMNS))
    }

    fn shortest_column(&self, columns: impl Iterator<Item = usize>, first: usize) -> usize {
        let mut best = first;
        let mut min_y = self.column_y(first);
        for column in columns {
            let y = self.column_y(column);
            if y < min_y {
                best = column;
                min_y = y;
            }
        }
        best
    }

    fn place(&mut self, card: &LayoutCard, column: usize) {
        let x = (COLUMN_WIDTH + COLUMN_GAP).mul_add(small_count(column - 1), BASE_X);
        let y = self.column_y(column);
        let width = section_width_px(card.width);
        self.positions
            .insert(card.id.clone(), CardPlacement { x, y, width });
        let next_y = y + card.height + COLUMN_GAP;
        let span = usize::try_from(card.width).unwrap_or(1);
        for covered in column..column + span {
            self.set_column_y(covered, next_y);
        }
        self.max_y = self.max_y.max(next_y);
    }

    fn primary_column(&mut self, card: &LayoutCard, max_columns: usize) -> Option<usize> {
        match card.group {
            1 if card.width == 1 => {
                Some(self.shortest_column(SECOND_COLUMN..=MIN_COLUMNS, FIRST_COLUMN))
            }
            1 => {
                let top = self.top_of_primary_columns();
                self.set_column_y(FIRST_COLUMN, top);
                Some(FIRST_COLUMN)
            }
            2 if max_columns >= GROUP2_COLUMN => Some(GROUP2_COLUMN),
            3 if max_columns >= GROUP3_COLUMN => Some(GROUP3_COLUMN),
            _ => None,
        }
    }

    fn fallback_column(&self, card: &LayoutCard, viewport_height: f32) -> usize {
        let limit = viewport_height.max(self.max_y);
        if self.column_y(MIN_COLUMNS) + card.height + FALLBACK_PAD >= limit {
            self.shortest_column((FIRST_COLUMN..=SECOND_COLUMN).rev(), MIN_COLUMNS)
        } else {
            MIN_COLUMNS
        }
    }

    fn level_primary_columns(&mut self) {
        let top = self.top_of_primary_columns();
        for column in FIRST_COLUMN..=MIN_COLUMNS {
            self.set_column_y(column, top);
        }
    }
}

fn max_columns(viewport_width: f32, viewport_height: f32) -> usize {
    let width = if viewport_width > 0.0 {
        viewport_width
    } else {
        DEFAULT_VIEWPORT_WIDTH
    };
    let portrait = viewport_width > 0.0 && viewport_height > 0.0 && width < viewport_height;
    if portrait {
        return MIN_COLUMNS;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "The column count of a positive viewport width is a small whole number."
    )]
    let fitted = (width / (COLUMN_WIDTH + COLUMN_GAP)).floor() as usize;
    fitted.max(MIN_COLUMNS)
}

/// Places the cards in 230 px columns with 8 px gaps, as upstream `CalcsTab:Draw`:
/// - Group 1 takes columns 1 to 3. A narrow card goes to the shortest column; a wide card starts
///   below all three.
/// - Group 2 stacks in column 4 and group 3 in column 5 when they fit and the view is not
///   portrait.
/// - With fewer than 5 columns, columns 1 to 3 are levelled, and group 3 (and group 2 without
///   column 4) stacks in column 3, then spills to the shortest of columns 3 to 1.
///
/// A viewport size of 0 means unknown.
#[must_use]
pub fn layout_calc_cards(
    cards: &[LayoutCard],
    viewport_width: f32,
    viewport_height: f32,
) -> CalcsLayout {
    let max_columns = max_columns(viewport_width, viewport_height);
    let mut state = LayoutState {
        column_y: Vec::new(),
        positions: HashMap::new(),
        max_y: BASE_Y,
    };
    for card in cards {
        if let Some(column) = state.primary_column(card, max_columns) {
            state.place(card, column);
        }
    }
    if max_columns < GROUP3_COLUMN {
        let viewport_height = if viewport_height > 0.0 {
            viewport_height
        } else {
            DEFAULT_VIEWPORT_HEIGHT
        };
        state.level_primary_columns();
        for card in cards {
            let fallback_group =
                card.group == 3 || (card.group == 2 && max_columns < GROUP2_COLUMN);
            if fallback_group && !state.positions.contains_key(&card.id) {
                let column = state.fallback_column(card, viewport_height);
                state.place(card, column);
            }
        }
    }
    let shown_columns = u32::try_from(max_columns.min(GROUP3_COLUMN)).unwrap_or(3);
    CalcsLayout {
        positions: state.positions,
        total_height: state.max_y + FALLBACK_PAD,
        total_width: BASE_X.mul_add(2.0, section_width_px(shown_columns)),
    }
}

#[cfg(test)]
#[path = "layout_tests.rs"]
mod tests;
