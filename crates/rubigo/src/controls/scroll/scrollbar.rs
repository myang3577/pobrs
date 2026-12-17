use std::{cell::Cell, rc::Rc};

use gpui::{
    App, Bounds, CursorStyle, DispatchPhase, Element, ElementId, GlobalElementId, Hitbox,
    HitboxBehavior, InspectorElementId, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, Refineable, ScrollHandle, Style, StyleRefinement, Styled,
    UniformListScrollHandle, Window, fill, point, px, relative, size,
};

use crate::Theme;

/// Which scroll axis a [`Scrollbar`] controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollAxis {
    /// Scroll along the Y axis.
    Vertical,
    /// Scroll along the X axis.
    Horizontal,
}

/// A scroll handle accepted by [`Scrollbar`].
///
/// Converts from both [`ScrollHandle`] and [`UniformListScrollHandle`].
#[derive(Clone)]
pub struct ScrollbarHandle(ScrollHandle);

impl From<ScrollHandle> for ScrollbarHandle {
    fn from(handle: ScrollHandle) -> Self {
        Self(handle)
    }
}

impl From<&ScrollHandle> for ScrollbarHandle {
    fn from(handle: &ScrollHandle) -> Self {
        Self(handle.clone())
    }
}

impl From<UniformListScrollHandle> for ScrollbarHandle {
    fn from(handle: UniformListScrollHandle) -> Self {
        Self(handle.0.borrow().base_handle.clone())
    }
}

impl From<&UniformListScrollHandle> for ScrollbarHandle {
    fn from(handle: &UniformListScrollHandle) -> Self {
        Self(handle.0.borrow().base_handle.clone())
    }
}

#[derive(Clone, Default)]
struct DragState {
    grab_offset: Rc<Cell<Option<Pixels>>>,
}

/// Themed scrollbar for a [`ScrollHandle`] or [`UniformListScrollHandle`].
///
/// Drag the thumb to scroll smoothly, or click the track on either side of the thumb to page by
/// one viewport. Place it next to the scrollable viewport in a flex container.
#[must_use]
pub struct Scrollbar {
    id: ElementId,
    axis: ScrollAxis,
    handle: ScrollHandle,
    style: StyleRefinement,
}

impl Scrollbar {
    /// Create a vertical scrollbar bound to `handle`.
    pub fn vertical(id: impl Into<ElementId>, handle: impl Into<ScrollbarHandle>) -> Self {
        Self::new(id, ScrollAxis::Vertical, handle)
    }

    /// Create a horizontal scrollbar bound to `handle`.
    pub fn horizontal(id: impl Into<ElementId>, handle: impl Into<ScrollbarHandle>) -> Self {
        Self::new(id, ScrollAxis::Horizontal, handle)
    }

    fn new(id: impl Into<ElementId>, axis: ScrollAxis, handle: impl Into<ScrollbarHandle>) -> Self {
        Self {
            id: id.into(),
            axis,
            handle: handle.into().0,
            style: StyleRefinement::default(),
        }
    }
}

impl Styled for Scrollbar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Layout geometry of the scrollbar thumb along its scroll axis.
#[derive(Clone, Copy, Debug)]
struct ThumbMetrics {
    track_origin: Pixels,
    thumb_start: Pixels,
    thumb_len: Pixels,
    travel: Pixels,
    viewport_len: Pixels,
    max_scroll: Pixels,
    scroll_pos: Pixels,
}

impl ThumbMetrics {
    fn compute(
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

    fn thumb_bounds(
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

    fn scroll_for_thumb_start(&self, thumb_start: Pixels) -> Pixels {
        if self.travel <= px(0.) {
            return px(0.);
        }
        let clamped = thumb_start.clamp(px(0.), self.travel);
        self.max_scroll * (clamped / self.travel)
    }

    fn paged_scroll(&self, click_axis: Pixels) -> Pixels {
        let thumb_edge = self.track_origin + self.thumb_start;
        let target = if click_axis < thumb_edge {
            self.scroll_pos - self.viewport_len
        } else {
            self.scroll_pos + self.viewport_len
        };
        target.clamp(px(0.), self.max_scroll)
    }
}

fn axis_coord(axis: ScrollAxis, position: Point<Pixels>) -> Pixels {
    match axis {
        ScrollAxis::Vertical => position.y,
        ScrollAxis::Horizontal => position.x,
    }
}

fn set_axis_scroll(handle: &ScrollHandle, axis: ScrollAxis, scroll_pos: Pixels) {
    let mut offset = handle.offset();
    match axis {
        ScrollAxis::Vertical => offset.y = -scroll_pos,
        ScrollAxis::Horizontal => offset.x = -scroll_pos,
    }
    handle.set_offset(offset);
}

#[doc(hidden)]
pub struct ScrollbarPrepaint {
    hitbox: Hitbox,
    drag: DragState,
}

impl Element for Scrollbar {
    type RequestLayoutState = ();
    type PrepaintState = ScrollbarPrepaint;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _global_id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let thickness = Theme::get(cx).space.scrollbar;
        let mut style = Style {
            flex_shrink: 0.,
            ..Style::default()
        };
        match self.axis {
            ScrollAxis::Vertical => {
                style.size.width = thickness.into();
                style.size.height = relative(1.).into();
            }
            ScrollAxis::Horizontal => {
                style.size.width = relative(1.).into();
                style.size.height = thickness.into();
            }
        }
        style.refine(&self.style);
        let id = window.request_layout(style, [], cx);
        (id, ())
    }

    fn prepaint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        _cx: &mut App,
    ) -> ScrollbarPrepaint {
        let drag = match global_id {
            Some(id) => window.with_element_state::<DragState, _>(id, |state, _| {
                let state = state.unwrap_or_default();
                (state.clone(), state)
            }),
            None => DragState::default(),
        };
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        ScrollbarPrepaint { hitbox, drag }
    }

    fn paint(
        &mut self,
        _global_id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        prepaint: &mut ScrollbarPrepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let theme = Theme::get(cx);
        let Some(metrics) = ThumbMetrics::compute(
            self.axis,
            bounds,
            self.handle.bounds(),
            self.handle.offset(),
            self.handle.max_offset(),
            theme.space.scrollbar_thumb_min,
        ) else {
            prepaint.drag.grab_offset.set(None);
            return;
        };

        let thumb_bounds = self.paint_track_and_thumb(bounds, metrics, prepaint, theme, window);
        self.register_mouse_listeners(metrics, thumb_bounds, prepaint, window);
    }
}

impl Scrollbar {
    fn paint_track_and_thumb(
        &self,
        bounds: Bounds<Pixels>,
        metrics: ThumbMetrics,
        prepaint: &ScrollbarPrepaint,
        theme: &Theme,
        window: &mut Window,
    ) -> Bounds<Pixels> {
        let colors = theme.controls.scrollbar;
        let hovered = prepaint.hitbox.is_hovered(window);
        let dragging = prepaint.drag.grab_offset.get().is_some();
        let (track_bg, thumb_bg) = if dragging {
            (colors.bg.active, colors.text.active)
        } else if hovered {
            (colors.bg.hover, colors.text.hover)
        } else {
            (colors.bg.normal, colors.text.normal)
        };

        window.paint_quad(fill(bounds, track_bg));
        let border_bounds = match self.axis {
            ScrollAxis::Vertical => {
                Bounds::new(bounds.origin, size(theme.border.width, bounds.size.height))
            }
            ScrollAxis::Horizontal => {
                Bounds::new(bounds.origin, size(bounds.size.width, theme.border.width))
            }
        };
        window.paint_quad(fill(border_bounds, colors.border.normal));

        let thumb_bounds = metrics.thumb_bounds(self.axis, bounds, theme.border.width);
        window.paint_quad(fill(thumb_bounds, thumb_bg));
        window.set_cursor_style(CursorStyle::PointingHand, &prepaint.hitbox);
        thumb_bounds
    }

    fn register_mouse_listeners(
        &self,
        metrics: ThumbMetrics,
        thumb_bounds: Bounds<Pixels>,
        prepaint: &ScrollbarPrepaint,
        window: &mut Window,
    ) {
        let axis = self.axis;
        let handle = self.handle.clone();
        let drag = prepaint.drag.clone();
        let hitbox = prepaint.hitbox.clone();
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble
                || event.button != MouseButton::Left
                || !hitbox.is_hovered(window)
            {
                return;
            }
            cx.stop_propagation();
            let click = axis_coord(axis, event.position);
            if thumb_bounds.contains(&event.position) {
                drag.grab_offset
                    .set(Some(click - (metrics.track_origin + metrics.thumb_start)));
            } else {
                set_axis_scroll(&handle, axis, metrics.paged_scroll(click));
            }
            window.refresh();
        });

        let handle = self.handle.clone();
        let drag = prepaint.drag.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, _| {
            if phase != DispatchPhase::Bubble {
                return;
            }
            let Some(grab_offset) = drag.grab_offset.get() else {
                return;
            };
            let pos = axis_coord(axis, event.position);
            let next_scroll =
                metrics.scroll_for_thumb_start(pos - metrics.track_origin - grab_offset);
            set_axis_scroll(&handle, axis, next_scroll);
            window.refresh();
        });

        let drag = prepaint.drag.clone();
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, _| {
            if phase == DispatchPhase::Bubble
                && event.button == MouseButton::Left
                && drag.grab_offset.take().is_some()
            {
                window.refresh();
            }
        });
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
