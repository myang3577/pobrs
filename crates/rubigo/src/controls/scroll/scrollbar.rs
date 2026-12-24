use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{
    App, Bounds, CursorStyle, DispatchPhase, Element, ElementId, GlobalElementId, Hitbox,
    HitboxBehavior, InspectorElementId, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, Position, Refineable, ScrollHandle, Style, StyleRefinement,
    Styled, UniformListScrollHandle, Window, fill, px, relative, size,
};

use super::metrics::ThumbMetrics;
use crate::Theme;

/// Duration an auto-hiding scrollbar remains visible after scroll movement stops.
const AUTO_HIDE_DELAY: Duration = Duration::from_millis(800);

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
struct ScrollbarState {
    grab_offset: Rc<Cell<Option<Pixels>>>,
    was_hovered: Rc<Cell<bool>>,
    last_offset: Rc<Cell<Option<Point<Pixels>>>>,
    scroll_visible_until: Rc<Cell<Option<Instant>>>,
}

/// Themed scrollbar for a [`ScrollHandle`] or [`UniformListScrollHandle`].
///
/// Drag the thumb to scroll smoothly, or click the track on either side of the thumb to page by
/// one viewport. Place it next to the scrollable viewport in a flex container, or enable
/// [`Scrollbar::overlay`] inside a `.relative()` container to float it over the trailing edge.
#[must_use]
pub struct Scrollbar {
    id: ElementId,
    axis: ScrollAxis,
    handle: ScrollHandle,
    overlay: bool,
    auto_hide: bool,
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

    /// Overlay the trailing edge of the parent container without reserving layout space.
    pub fn overlay(mut self) -> Self {
        self.overlay = true;
        self
    }

    /// Hide the scrollbar when idle, painting it only while hovered, dragging, or scrolling.
    pub fn auto_hide(mut self) -> Self {
        self.auto_hide = true;
        self
    }

    fn new(id: impl Into<ElementId>, axis: ScrollAxis, handle: impl Into<ScrollbarHandle>) -> Self {
        Self {
            id: id.into(),
            axis,
            handle: handle.into().0,
            overlay: false,
            auto_hide: false,
            style: StyleRefinement::default(),
        }
    }
}

impl Styled for Scrollbar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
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
    state: ScrollbarState,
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
        if self.overlay {
            style.position = Position::Absolute;
            match self.axis {
                ScrollAxis::Vertical => {
                    style.inset.top = px(0.).into();
                    style.inset.bottom = px(0.).into();
                    style.inset.right = px(0.).into();
                    style.size.width = thickness.into();
                }
                ScrollAxis::Horizontal => {
                    style.inset.left = px(0.).into();
                    style.inset.right = px(0.).into();
                    style.inset.bottom = px(0.).into();
                    style.size.height = thickness.into();
                }
            }
        } else {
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
        let state = match global_id {
            Some(id) => window.with_element_state::<ScrollbarState, _>(id, |state, _| {
                let state = state.unwrap_or_default();
                (state.clone(), state)
            }),
            None => ScrollbarState::default(),
        };
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        ScrollbarPrepaint { hitbox, state }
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
        let min_thumb = Theme::get(cx).space.scrollbar_thumb_min;
        let Some(metrics) = ThumbMetrics::compute(
            self.axis,
            bounds,
            self.handle.bounds(),
            self.handle.offset(),
            self.handle.max_offset(),
            min_thumb,
        ) else {
            prepaint.state.grab_offset.set(None);
            prepaint.state.scroll_visible_until.set(None);
            prepaint.state.last_offset.set(Some(self.handle.offset()));
            return;
        };

        if self.auto_hide {
            self.track_scroll_activity(&prepaint.state, window, cx);
        }

        let theme = Theme::get(cx);

        let hovered = prepaint.hitbox.is_hovered(window);
        prepaint.state.was_hovered.set(hovered);
        let dragging = prepaint.state.grab_offset.get().is_some();
        let scrolling = prepaint
            .state
            .scroll_visible_until
            .get()
            .is_some_and(|until| Instant::now() < until);
        let visible = !self.auto_hide || hovered || dragging || scrolling;

        let thumb_bounds = if visible {
            self.paint_track_and_thumb(bounds, metrics, hovered, dragging, prepaint, theme, window)
        } else {
            metrics.thumb_bounds(self.axis, bounds, theme.border.width)
        };
        self.register_mouse_listeners(metrics, thumb_bounds, prepaint, window);
    }
}

impl Scrollbar {
    fn track_scroll_activity(&self, state: &ScrollbarState, window: &mut Window, cx: &mut App) {
        let current_offset = self.handle.offset();
        if let Some(prev) = state.last_offset.replace(Some(current_offset))
            && prev != current_offset
        {
            let deadline = Instant::now() + AUTO_HIDE_DELAY;
            state.scroll_visible_until.set(Some(deadline));
            let visible_until = state.scroll_visible_until.clone();
            let bg = cx.background_executor().clone();
            window
                .spawn(cx, async move |cx| {
                    bg.timer(AUTO_HIDE_DELAY).await;
                    if visible_until.get() == Some(deadline) {
                        visible_until.set(None);
                        let _ = cx.update(|window, _| window.refresh());
                    }
                })
                .detach();
        }
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "Painting track and thumb needs geometry, interaction flags, and GPUI paint context."
    )]
    fn paint_track_and_thumb(
        &self,
        bounds: Bounds<Pixels>,
        metrics: ThumbMetrics,
        hovered: bool,
        dragging: bool,
        prepaint: &ScrollbarPrepaint,
        theme: &Theme,
        window: &mut Window,
    ) -> Bounds<Pixels> {
        let colors = theme.controls.scrollbar;
        let (track_bg, thumb_bg) = if dragging {
            (colors.bg.active, colors.text.active)
        } else if hovered {
            (colors.bg.hover, colors.text.hover)
        } else {
            (colors.bg.normal, colors.text.normal)
        };

        window.paint_quad(fill(bounds, track_bg));
        if !self.overlay {
            let border_bounds = match self.axis {
                ScrollAxis::Vertical => {
                    Bounds::new(bounds.origin, size(theme.border.width, bounds.size.height))
                }
                ScrollAxis::Horizontal => {
                    Bounds::new(bounds.origin, size(bounds.size.width, theme.border.width))
                }
            };
            window.paint_quad(fill(border_bounds, colors.border.normal));
        }

        let thumb_bounds = metrics.thumb_bounds(self.axis, bounds, theme.border.width);
        window.paint_quad(fill(thumb_bounds, thumb_bg).corner_radii(px(5.)));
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
        let state = prepaint.state.clone();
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
                state
                    .grab_offset
                    .set(Some(click - (metrics.track_origin + metrics.thumb_start)));
            } else {
                set_axis_scroll(&handle, axis, metrics.paged_scroll(click));
            }
            window.refresh();
        });

        let handle = self.handle.clone();
        let state = prepaint.state.clone();
        let hitbox = prepaint.hitbox.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, _| {
            if phase != DispatchPhase::Bubble {
                return;
            }
            let hovered = hitbox.is_hovered(window);
            if state.was_hovered.replace(hovered) != hovered {
                window.refresh();
            }
            let Some(grab_offset) = state.grab_offset.get() else {
                return;
            };
            let pos = axis_coord(axis, event.position);
            let next_scroll =
                metrics.scroll_for_thumb_start(pos - metrics.track_origin - grab_offset);
            set_axis_scroll(&handle, axis, next_scroll);
            window.refresh();
        });

        let state = prepaint.state.clone();
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, _| {
            if phase == DispatchPhase::Bubble
                && event.button == MouseButton::Left
                && state.grab_offset.take().is_some()
            {
                window.refresh();
            }
        });
    }
}
