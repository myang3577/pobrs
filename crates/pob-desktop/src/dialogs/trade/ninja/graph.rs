//! The graph of a price on poe.ninja over the last 7 days.

use gpui::{
    App, Bounds, Hsla, PathBuilder, Pixels, Window, canvas, div, point, prelude::*, px, size,
};
use rubigo::Theme;

const WIDTH: f32 = 104.;
const HEIGHT: f32 = 28.;
const LINE_WIDTH: f32 = 1.5;
/// The size of the point at the last price.
const POINT_SIZE: f32 = 6.;

/// The lines of the graph of `trend`, the change on each day in percent. A point has its place from
/// the left and from the top, from 0 to 1. A day without a price is a gap between two lines.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "a week has 7 points, and each place is from 0 to 1"
)]
fn lines(trend: &[Option<f64>]) -> Vec<Vec<(f32, f32)>> {
    let known = || trend.iter().flatten().copied();
    let lowest = known().fold(f64::INFINITY, f64::min);
    let height = known().fold(f64::NEG_INFINITY, f64::max) - lowest;
    let mut lines = vec![Vec::new()];
    let mut left = 0.0;
    let step = 1.0 / (trend.len().max(2) - 1) as f32;
    for change in trend {
        match (change, lines.last_mut()) {
            (Some(change), Some(line)) => {
                // A price that does not change is a line in the middle.
                let top = if height > 0.0 {
                    1.0 - (change - lowest) / height
                } else {
                    0.5
                };
                line.push((left, top as f32));
            }
            _ => lines.push(Vec::new()),
        }
        left += step;
    }
    lines.retain(|line| !line.is_empty());
    lines
}

fn paint(lines: &[Vec<(f32, f32)>], bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let place = |(left, top): (f32, f32)| {
        bounds.origin + point(bounds.size.width * left, bounds.size.height * top)
    };
    for line in lines {
        let mut path = PathBuilder::stroke(px(LINE_WIDTH));
        for (index, at) in line.iter().enumerate() {
            if index == 0 {
                path.move_to(place(*at));
            } else {
                path.line_to(place(*at));
            }
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    }
    // A day between two gaps has no line, so it gets a point too.
    let lonely = lines.iter().filter(|line| line.len() == 1);
    let half = px(POINT_SIZE / 2.);
    for at in lonely.chain(lines.last()).filter_map(|line| line.last()) {
        let origin = place(*at) - point(half, half);
        let bounds = Bounds::new(origin, size(px(POINT_SIZE), px(POINT_SIZE)));
        window.paint_quad(gpui::fill(bounds, color).corner_radii(half));
    }
}

/// The graph of `trend`, the change of a price on each day in percent. `None` without a change.
pub(super) fn price_graph(trend: &[Option<f64>], cx: &App) -> Option<impl IntoElement + use<>> {
    let lines = lines(trend);
    if lines.is_empty() {
        return None;
    }
    let color = Theme::get(cx).colors.text_muted;
    let graph = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| paint(&lines, bounds, color, window),
    );
    Some(
        div()
            .debug_selector(|| "price-graph".to_owned())
            .flex_none()
            .w(px(WIDTH))
            .h(px(HEIGHT))
            .p(px(POINT_SIZE / 2.))
            .child(graph.size_full()),
    )
}

#[cfg(test)]
mod tests {
    use super::lines;

    #[test]
    fn a_graph_goes_from_the_first_day_to_the_last() {
        let trend = [Some(0.0), Some(-10.0), Some(10.0)];
        assert_eq!(lines(&trend), [vec![(0.0, 0.5), (0.5, 1.0), (1.0, 0.0)]]);
        assert_eq!(lines(&[Some(3.0); 2]), [vec![(0.0, 0.5), (1.0, 0.5)]]);
    }

    #[test]
    fn a_day_without_a_price_is_a_gap() {
        let trend = [None, Some(0.0), None, Some(4.0), None];
        assert_eq!(lines(&trend), [vec![(0.25, 1.0)], vec![(0.75, 0.0)]]);
        assert_eq!(lines(&[]), [] as [Vec<(f32, f32)>; 0]);
    }
}
