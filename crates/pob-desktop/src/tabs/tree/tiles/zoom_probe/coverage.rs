use pob_tree_model::geometry::Size;

use super::super::layer::TileDraw;

/// If an edge is uncovered, measure the uncovered strip across the view center.
pub(super) fn gap(draws: &[TileDraw], view: Size) -> f64 {
    let horizontal = draws.iter().map(|draw| {
        (
            draw.origin.x,
            draw.size.width,
            draw.origin.y,
            draw.size.height,
        )
    });
    let vertical = draws.iter().map(|draw| {
        (
            draw.origin.y,
            draw.size.height,
            draw.origin.x,
            draw.size.width,
        )
    });
    widest_gap(horizontal, view.width, view.height).max(widest_gap(
        vertical,
        view.height,
        view.width,
    ))
}

pub(super) fn complete(draws: &[TileDraw], view: Size) -> bool {
    let mut lines = vec![0.0, view.height];
    let mut spans = Vec::new();
    for draw in draws {
        let top = draw.origin.y;
        let bottom = top + draw.size.height;
        lines.extend([top.clamp(0.0, view.height), bottom.clamp(0.0, view.height)]);
        spans.push((draw.origin.x, draw.origin.x + draw.size.width, top, bottom));
    }
    lines.sort_by(f64::total_cmp);
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    lines
        .windows(2)
        .filter(|band| band[1] - band[0] > 1e-6)
        .all(|band| line_gap(&spans, view.width, f64::midpoint(band[0], band[1])) < 1e-6)
}

fn widest_gap(
    rectangles: impl Iterator<Item = (f64, f64, f64, f64)>,
    width: f64,
    height: f64,
) -> f64 {
    let mut spans: Vec<_> = rectangles
        .map(|(x, w, y, h)| (x, x + w, y, y + h))
        .collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    line_gap(&spans, width, height / 2.0)
}

fn line_gap(spans: &[(f64, f64, f64, f64)], width: f64, y: f64) -> f64 {
    let mut gap: f64 = 0.0;
    let mut edge: f64 = 0.0;
    for &(start, end, top, bottom) in spans {
        if top <= y && y < bottom {
            gap = gap.max(start.min(width) - edge);
            edge = edge.max(end.min(width));
        }
    }
    gap.max(width - edge)
}
