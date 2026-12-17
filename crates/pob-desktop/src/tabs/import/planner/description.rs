//! Planner description sizing and its drag handle.

use std::cell::Cell;

use gpui::{
    Context, CursorStyle, DragMoveEvent, EmptyView, IntoElement, PathBuilder, Pixels, Point, Size,
    canvas, div, point, prelude::*, px, size,
};
use rubigo::Theme;

use super::PlannerSection;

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
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, _| {
                        for length in [px(4.), px(8.)] {
                            let corner = bounds.bottom_right() - point(px(2.), px(2.));
                            let mut stroke = PathBuilder::stroke(px(1.));
                            stroke.move_to(corner - point(length, px(0.)));
                            stroke.line_to(corner - point(px(0.), length));
                            if let Ok(path) = stroke.build() {
                                window.paint_path(path, color);
                            }
                        }
                    },
                )
                .size_full(),
            )
    }
}
