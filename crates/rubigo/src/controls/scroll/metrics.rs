use gpui::{Bounds, Pixels, Point, point, px, size};

use super::ScrollAxis;

/// Layout geometry of the scrollbar thumb along its scroll axis.
#[derive(Clone, Copy, Debug)]
pub(super) struct ThumbMetrics {
    pub(super) track_origin: Pixels,
    pub(super) thumb_start: Pixels,
    pub(super) thumb_len: Pixels,
    pub(super) travel: Pixels,
    pub(super) viewport_len: Pixels,
    pub(super) max_scroll: Pixels,
    pub(super) scroll_pos: Pixels,
}

impl ThumbMetrics {
    pub(super) fn compute(
        axis: ScrollAxis,
        track_bounds: Bounds<Pixels>,
        viewport: Bounds<Pixels>,
        offset: Point<Pixels>,
        max_offset: Point<Pixels>,
        min_thumb: Pixels,
    ) -> Option<Self> {
        let (track_origin, track_len, viewport_len, max_scroll, raw_offset) = match axis {
            ScrollAxis::Vertical => (
                track_bounds.top(),
                track_bounds.size.height,
                viewport.size.height,
                max_offset.y,
                offset.y,
            ),
            ScrollAxis::Horizontal => (
                track_bounds.left(),
                track_bounds.size.width,
                viewport.size.width,
                max_offset.x,
                offset.x,
            ),
        };
        if max_scroll <= px(0.) || track_len <= px(0.) {
            return None;
        }
        let viewport_len = if viewport_len > px(0.) {
            viewport_len
        } else {
            track_len
        };
        let content_len = viewport_len + max_scroll;
        let thumb_len = (track_len * (viewport_len / content_len))
            .max(min_thumb)
            .min(track_len);
        let travel = (track_len - thumb_len).max(px(0.));
        let scroll_pos = (-raw_offset).clamp(px(0.), max_scroll);
        let thumb_start = if max_scroll > px(0.) {
            travel * (scroll_pos / max_scroll)
        } else {
            px(0.)
        };
        Some(Self {
            track_origin,
            thumb_start,
            thumb_len,
            travel,
            viewport_len,
            max_scroll,
            scroll_pos,
        })
    }

    pub(super) fn thumb_bounds(
        &self,
        axis: ScrollAxis,
        track: Bounds<Pixels>,
        inset: Pixels,
    ) -> Bounds<Pixels> {
        let pad = inset * 2.;
        match axis {
            ScrollAxis::Vertical => Bounds::new(
                point(track.left() + pad, track.top() + self.thumb_start + inset),
                size(
                    (track.size.width - pad * 2.).max(px(2.)),
                    (self.thumb_len - pad).max(px(4.)),
                ),
            ),
            ScrollAxis::Horizontal => Bounds::new(
                point(track.left() + self.thumb_start + inset, track.top() + pad),
                size(
                    (self.thumb_len - pad).max(px(4.)),
                    (track.size.height - pad * 2.).max(px(2.)),
                ),
            ),
        }
    }

    pub(super) fn scroll_for_thumb_start(&self, thumb_start: Pixels) -> Pixels {
        if self.travel <= px(0.) {
            return px(0.);
        }
        let clamped = thumb_start.clamp(px(0.), self.travel);
        self.max_scroll * (clamped / self.travel)
    }

    pub(super) fn paged_scroll(&self, click_axis: Pixels) -> Pixels {
        let thumb_edge = self.track_origin + self.thumb_start;
        let target = if click_axis < thumb_edge {
            self.scroll_pos - self.viewport_len
        } else {
            self.scroll_pos + self.viewport_len
        };
        target.clamp(px(0.), self.max_scroll)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, point, px, size};

    use super::{ScrollAxis, ThumbMetrics};

    #[test]
    fn thumb_hides_when_content_fits() {
        let track = Bounds::new(point(px(0.), px(0.)), size(px(10.), px(100.)));
        assert!(
            ThumbMetrics::compute(
                ScrollAxis::Vertical,
                track,
                track,
                point(px(0.), px(0.)),
                point(px(0.), px(0.)),
                px(24.),
            )
            .is_none()
        );
    }

    #[test]
    fn thumb_clamps_to_minimum_length_and_pages_within_bounds() {
        let track = Bounds::new(point(px(0.), px(10.)), size(px(10.), px(100.)));
        let viewport = Bounds::new(point(px(0.), px(10.)), size(px(200.), px(100.)));
        let metrics = ThumbMetrics::compute(
            ScrollAxis::Vertical,
            track,
            viewport,
            point(px(0.), px(-200.)),
            point(px(0.), px(1900.)),
            px(24.),
        );
        let Some(metrics) = metrics else {
            return;
        };
        assert_eq!(metrics.thumb_len, px(24.));
        assert_eq!(metrics.paged_scroll(px(95.)), px(300.));
        assert_eq!(metrics.paged_scroll(px(12.)), px(100.));
        assert_eq!(metrics.scroll_for_thumb_start(px(0.)), px(0.));
        assert_eq!(metrics.scroll_for_thumb_start(metrics.travel), px(1900.));
    }
}
