//! Multi-column balancing for tall tooltips, as upstream `Tooltip:CalculateColumns` starts a new
//! column at a block that does not fit the view. Item cards use it too.

/// Horizontal and vertical padding reserved inside the view when clamping a tooltip.
pub const TOOLTIP_PADDING: f32 = 8.0;
const HEADER_ESTIMATE: f32 = 48.0;
const LINE_ESTIMATE: f32 = 16.5;
const SECTION_OVERHEAD: f32 = 9.0;

/// Maximum height of a tooltip inside a view of `stage_height`.
#[must_use]
pub fn tooltip_max_height(stage_height: f32) -> f32 {
    (stage_height - TOOLTIP_PADDING * 2.0).max(0.0)
}

/// Estimates how many columns are needed to fit blocks of `block_heights` into `max_height`.
#[must_use]
pub fn tooltip_column_count(block_heights: &[f32], max_height: f32) -> usize {
    if max_height <= 0.0 || block_heights.is_empty() {
        return 1;
    }
    let mut columns = 1usize;
    let mut used = 0.0f32;
    for &height in block_heights {
        if used > 0.0 && used + height > max_height {
            columns += 1;
            used = height;
        } else {
            used += height;
        }
    }
    let total: f32 = block_heights.iter().sum();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Column count is a small positive integer."
    )]
    let by_total = (total / max_height).ceil().max(1.0) as usize;
    columns.max(by_total)
}

/// Estimates the height of a body block given its line count.
#[must_use]
pub fn estimate_block_height(line_count: usize) -> f32 {
    if line_count == 0 {
        return 0.0;
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "Tooltip line count is small and fits f32 exactly."
    )]
    let lines = line_count as f32;
    SECTION_OVERHEAD + lines * LINE_ESTIMATE
}

/// Splits `blocks` (paired with estimated heights) into balanced columns when they exceed
/// `max_height`. Returns a single column when everything fits.
#[must_use]
pub fn split_into_columns<T>(blocks: Vec<(f32, T)>, max_height: Option<f32>) -> Vec<Vec<T>> {
    let Some(limit) = max_height else {
        return vec![blocks.into_iter().map(|(_, item)| item).collect()];
    };
    let available = (limit - HEADER_ESTIMATE).max(LINE_ESTIMATE * 4.0);
    let heights: Vec<f32> = blocks.iter().map(|(h, _)| *h).collect();
    let count = tooltip_column_count(&heights, available).min(4);
    if count <= 1 {
        return vec![blocks.into_iter().map(|(_, item)| item).collect()];
    }
    let total: f32 = heights.iter().sum();
    #[expect(clippy::cast_precision_loss, reason = "Column count is at most 4.")]
    let target = (total / count as f32).max(LINE_ESTIMATE * 2.0);
    let mut columns: Vec<Vec<T>> = Vec::with_capacity(count);
    let mut current: Vec<T> = Vec::new();
    let mut used = 0.0f32;
    for (height, item) in blocks {
        if !current.is_empty() && used + height > target && columns.len() + 1 < count {
            columns.push(current);
            current = Vec::new();
            used = 0.0;
        }
        used += height;
        current.push(item);
    }
    if !current.is_empty() {
        columns.push(current);
    }
    columns
}

#[cfg(test)]
mod tests {
    use super::{split_into_columns, tooltip_column_count, tooltip_max_height};

    #[test]
    fn keeps_one_column_when_blocks_fit() {
        assert_eq!(tooltip_column_count(&[40.0, 50.0, 60.0], 200.0), 1);
    }

    #[test]
    fn splits_into_multiple_columns_when_tall() {
        assert_eq!(tooltip_column_count(&[120.0, 120.0, 120.0], 200.0), 3);
        let cols = split_into_columns(vec![(120.0, "a"), (120.0, "b"), (120.0, "c")], Some(260.0));
        assert!(cols.len() >= 2);
        let flat: Vec<&str> = cols.into_iter().flatten().collect();
        assert_eq!(flat, vec!["a", "b", "c"]);
    }

    #[test]
    fn reserves_vertical_stage_padding() {
        assert!((tooltip_max_height(500.0) - 484.0).abs() < f32::EPSILON);
    }
}
