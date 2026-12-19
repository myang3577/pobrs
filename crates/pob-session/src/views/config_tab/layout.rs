//! Column packing for configuration sections.

/// Width of a configuration section in pixels.
pub const SECTION_WIDTH: f32 = 360.;
/// Gap between columns in pixels.
pub const COLUMN_GAP: f32 = 10.;
/// Gap between sections in pixels.
pub const SECTION_GAP: f32 = 18.;
const FIT_MARGIN: f32 = 28.;

/// Size of a section before packing.
#[derive(Debug, Clone, Copy)]
pub struct SectionSize {
    /// Preferred column, numbered from one.
    pub column: Option<u8>,
    /// Measured section height.
    pub height: f32,
}

/// Position of a section in the catalog.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SectionPosition {
    /// Column index, numbered from zero.
    pub column: usize,
    /// Distance from the top of the column.
    pub offset: f32,
}

/// Number of columns that fit in the available width.
#[must_use]
pub fn column_count(width: f32, section_width: f32) -> usize {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "The column count is a small positive integer."
    )]
    let count = ((width + COLUMN_GAP) / (section_width + COLUMN_GAP))
        .floor()
        .max(1.) as usize;
    count
}

/// Packs sections into the preferred column while they fit, then into the shortest column.
/// Use the viewport height so scrolling leaves the positions stable.
#[must_use]
pub fn section_positions(
    sections: &[SectionSize],
    count: usize,
    height: f32,
    section_gap: f32,
) -> Vec<SectionPosition> {
    let mut heights = vec![0_f32; count.max(1)];
    sections
        .iter()
        .map(|section| {
            let preferred = section
                .column
                .and_then(|column| usize::from(column).checked_sub(1));
            let column = preferred
                .filter(|index| {
                    heights
                        .get(*index)
                        .is_some_and(|top| top + section.height + FIT_MARGIN <= height)
                })
                .unwrap_or_else(|| {
                    heights
                        .iter()
                        .enumerate()
                        .min_by(|(_, left), (_, right)| left.total_cmp(right))
                        .map_or(0, |(index, _)| index)
                });
            let offset = heights[column];
            heights[column] += section.height + section_gap;
            SectionPosition { column, offset }
        })
        .collect()
}
