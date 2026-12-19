use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{App, IsZero, Pixels, Point, ScrollEvent, ScrollHandle, Window, point, px};

use super::ScrollAxes;

/// Time a notched mouse wheel step takes to glide to its target.
pub(super) const GLIDE_DURATION: Duration = Duration::from_millis(120);

/// A glide of the scroll offset from `from` to `to` that started at `start`.
#[derive(Clone, Copy, Debug)]
struct Glide {
    from: Point<Pixels>,
    to: Point<Pixels>,
    start: Instant,
    /// The offset that the last step set, so an offset change from elsewhere stops the glide.
    last: Point<Pixels>,
}

/// Wheel state of one scroll viewport that lives across frames.
#[derive(Default)]
pub(super) struct WheelState {
    /// The offset before the next wheel event: the offset after the last prepaint or the last wheel
    /// event that this state handled.
    rest: Cell<Point<Pixels>>,
    glide: Cell<Option<Glide>>,
}

impl WheelState {
    /// Advances the glide after the viewport prepaints and records the resting offset.
    pub(super) fn step(&self, handle: &ScrollHandle, window: &mut Window, cx: &App) {
        let offset = handle.offset();
        let Some(glide) = self.glide.get() else {
            self.rest.set(offset);
            return;
        };
        if offset != glide.last {
            self.glide.set(None);
            self.rest.set(offset);
            return;
        }
        let elapsed = cx
            .background_executor()
            .now()
            .saturating_duration_since(glide.start);
        let progress = (elapsed.as_secs_f32() / GLIDE_DURATION.as_secs_f32()).min(1.);
        let next = if progress >= 1. {
            glide.to
        } else {
            let eased = 1. - (1. - progress).powi(3);
            glide.from + (glide.to - glide.from) * eased
        };
        handle.set_offset(next);
        self.rest.set(next);
        if progress >= 1. {
            self.glide.set(None);
        } else {
            self.glide.set(Some(Glide {
                last: next,
                ..glide
            }));
            window.request_animation_frame();
        }
    }

    /// Corrects the offset change that GPUI's scroll listener made for `event`, which ran before
    /// this listener: Shift turns a vertical wheel into a horizontal scroll when the viewport
    /// scrolls on both axes, and a notched wheel glides instead of jumping.
    pub(super) fn on_wheel(
        &self,
        event: &ScrollEvent,
        axes: ScrollAxes,
        handle: &ScrollHandle,
        window: &mut Window,
        cx: &App,
    ) {
        let before = self.rest.get();
        let mut applied = handle.offset() - before;
        if event.modifiers.shift && axes == ScrollAxes::Both && applied.x.is_zero() {
            applied = point(applied.y, px(0.));
        }
        if event.delta.precise() || cx.reduce_motion() {
            self.glide.set(None);
            let target = clamp_offset(before + applied, handle);
            handle.set_offset(target);
            self.rest.set(target);
            return;
        }
        let base = self.glide.get().map_or(before, |glide| glide.to);
        let to = clamp_offset(base + applied, handle);
        handle.set_offset(before);
        if to == before {
            self.glide.set(None);
            return;
        }
        self.glide.set(Some(Glide {
            from: before,
            to,
            start: cx.background_executor().now(),
            last: before,
        }));
        window.refresh();
    }
}

/// Clamps `offset` to the scroll range of `handle`.
fn clamp_offset(offset: Point<Pixels>, handle: &ScrollHandle) -> Point<Pixels> {
    let max = handle.max_offset();
    point(
        offset.x.clamp(-max.x, px(0.)),
        offset.y.clamp(-max.y, px(0.)),
    )
}

/// Returns the wheel state of the viewport that is prepainting.
pub(super) fn wheel_state(window: &mut Window) -> Rc<WheelState> {
    window.with_global_id("wheel-scroll".into(), |global_id, window| {
        window.with_element_state::<Rc<WheelState>, _>(global_id, |state, _| {
            let state = state.unwrap_or_default();
            (Rc::clone(&state), state)
        })
    })
}
