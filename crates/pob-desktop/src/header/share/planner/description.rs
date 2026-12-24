//! Planner description sizing and its drag handle.

use std::cell::Cell;

use gpui::{
    Context, CursorStyle, DragMoveEvent, EmptyView, IntoElement, Pixels, Point, Size, div,
    prelude::*, px, size,
};
use rubigo::Theme;

use super::PlannerSection;
use crate::widgets::form::resize_grip::resize_grip_lines;

struct DescriptionDrag {
    start: Cell<Point<Pixels>>,
    initial_size: Cell<Option<Size<Pixels>>>,
}

impl PlannerSection {
    pub(super) fn render_description(&self, cx: &Context<Self>) -> impl IntoElement {
        div()
            .id("planner-description")
            .debug_selector(|| "planner-description".to_owned())
            .relative()
            .w_full()
            .max_w_full()
            .h(self.description_size.map_or(px(80.), |size| size.height))
            .when_some(self.description_size, |el, size| el.w(size.width))
            .on_drag_move(cx.listener(Self::resize_description))
            .child(self.description.clone())
            .child(Self::description_grip(cx))
    }

    fn resize_description(
        &mut self,
        event: &DragMoveEvent<DescriptionDrag>,
        _: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        let drag = event.drag(cx);
        let initial = drag.initial_size.get().unwrap_or(event.bounds.size);
        drag.initial_size.set(Some(initial));
        let delta = event.event.position - drag.start.get();
        self.description_size = Some(size(
            (initial.width + delta.x).max(px(80.)),
            (initial.height + delta.y).max(px(26.)),
        ));
        cx.notify();
    }

    fn description_grip(cx: &Context<Self>) -> impl IntoElement {
        let color = Theme::get(cx).colors.text_muted;
        div()
            .id("planner-description-resize")
            .debug_selector(|| "planner-description-resize".to_owned())
            .absolute()
            .bottom_0()
            .right_0()
            .size(px(14.))
            .cursor(CursorStyle::ResizeUpLeftDownRight)
            .on_drag(
                DescriptionDrag {
                    start: Cell::default(),
                    initial_size: Cell::default(),
                },
                |drag, _, window, cx| {
                    drag.start.set(window.mouse_position());
                    drag.initial_size.set(None);
                    cx.new(|_| EmptyView)
                },
            )
            .child(resize_grip_lines(color))
    }
}
