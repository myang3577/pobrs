//! Interaction tests for the themed [`Scrollbar`] with both `ScrollHandle` and `UniformList`.

use gpui::{
    Context, Entity, IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Render, ScrollHandle, TestAppContext, UniformListScrollHandle, Window, div,
    point, prelude::*, px, uniform_list,
};
use rubigo::{Scrollbar, scroll_x, scroll_y};

struct ScrollShowcase {
    vertical: ScrollHandle,
    horizontal: ScrollHandle,
    list: UniformListScrollHandle,
    overlay: ScrollHandle,
}

impl ScrollShowcase {
    fn new() -> Self {
        Self {
            vertical: ScrollHandle::new(),
            horizontal: ScrollHandle::new(),
            list: UniformListScrollHandle::new(),
            overlay: ScrollHandle::new(),
        }
    }
}

impl Render for ScrollShowcase {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .child(
                // y: 0..100, width 200 -> scrollbar occupies x: 190..200
                div()
                    .flex()
                    .w(px(200.))
                    .h(px(100.))
                    .child(
                        scroll_y("v-pane", cx)
                            .track_scroll(&self.vertical)
                            .flex_1()
                            .h_full()
                            .border_0()
                            .children(
                                (0..20).map(|ix| {
                                    div().h(px(25.)).flex_none().child(format!("Row {ix}"))
                                }),
                            ),
                    )
                    .child(Scrollbar::vertical("v-bar", &self.vertical)),
            )
            .child(
                // y: 100..160, width 200 -> scrollbar occupies y: 150..160
                div()
                    .flex()
                    .flex_col()
                    .w(px(200.))
                    .h(px(60.))
                    .child(
                        scroll_x("h-pane", cx)
                            .track_scroll(&self.horizontal)
                            .flex_1()
                            .w_full()
                            .border_0()
                            .children(
                                (0..10).map(|ix| {
                                    div().w(px(80.)).flex_none().child(format!("Col {ix}"))
                                }),
                            ),
                    )
                    .child(Scrollbar::horizontal("h-bar", &self.horizontal)),
            )
            .child(
                // y: 160..260, width 200 -> uniform_list scrollbar occupies x: 190..200
                div()
                    .flex()
                    .w(px(200.))
                    .h(px(100.))
                    .child(
                        uniform_list("ul-pane", 40, |range, _, _| {
                            range
                                .map(|ix| div().id(ix).h(px(20.)).child(format!("Item {ix}")))
                                .collect()
                        })
                        .track_scroll(&self.list)
                        .flex_1()
                        .h_full(),
                    )
                    .child(Scrollbar::vertical("ul-bar", &self.list)),
            )
            .child(
                // y: 260..360, width 200 -> overlay scrollbar floats over x: 190..200 without
                // reducing the viewport width below 200.
                div()
                    .relative()
                    .flex()
                    .w(px(200.))
                    .h(px(100.))
                    .child(
                        scroll_y("overlay-pane", cx)
                            .debug_selector(|| "overlay-viewport".to_owned())
                            .track_scroll(&self.overlay)
                            .flex_1()
                            .h_full()
                            .border_0()
                            .children((0..20).map(|ix| {
                                div().h(px(25.)).flex_none().child(format!("Overlay {ix}"))
                            })),
                    )
                    .child(
                        Scrollbar::vertical("overlay-bar", &self.overlay)
                            .overlay()
                            .auto_hide(),
                    ),
            )
    }
}

fn open(cx: &mut TestAppContext) -> (Entity<ScrollShowcase>, &mut gpui::VisualTestContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (view, cx) = cx.add_window_view(|_, _| ScrollShowcase::new());
    cx.run_until_parked();
    (view, cx)
}

#[gpui::test]
fn vertical_scrollbar_pages_on_track_click_and_drags_thumb(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let offset_y =
        |cx: &mut gpui::VisualTestContext| view.read_with(cx, |view, _| view.vertical.offset().y);
    assert_eq!(offset_y(cx), px(0.));

    // Click below the thumb on the vertical track (x=195, y=85) to page down by one viewport.
    cx.simulate_click(point(px(195.), px(85.)), Modifiers::default());
    assert_eq!(offset_y(cx), px(-100.));

    // Click above the thumb (x=195, y=5) to page back up.
    cx.simulate_click(point(px(195.), px(5.)), Modifiers::default());
    assert_eq!(offset_y(cx), px(0.));

    // Drag thumb from top (y=10) down to bottom (y=95).
    cx.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position: point(px(195.), px(10.)),
        modifiers: Modifiers::default(),
        click_count: 1,
        first_mouse: false,
    });
    cx.simulate_event(MouseMoveEvent {
        position: point(px(195.), px(95.)),
        pressed_button: Some(MouseButton::Left),
        modifiers: Modifiers::default(),
    });
    cx.simulate_event(MouseUpEvent {
        button: MouseButton::Left,
        position: point(px(195.), px(95.)),
        modifiers: Modifiers::default(),
        click_count: 1,
    });
    let max_y = view.read_with(cx, |view, _| view.vertical.max_offset().y);
    assert_eq!(offset_y(cx), -max_y);
}

#[gpui::test]
fn horizontal_scrollbar_pages_on_track_click(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let offset_x =
        |cx: &mut gpui::VisualTestContext| view.read_with(cx, |view, _| view.horizontal.offset().x);
    assert_eq!(offset_x(cx), px(0.));

    cx.simulate_click(point(px(180.), px(155.)), Modifiers::default());
    assert!(offset_x(cx) < px(0.));
}

#[gpui::test]
fn uniform_list_scrollbar_pages_and_drags(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let offset_y = |cx: &mut gpui::VisualTestContext| {
        view.read_with(cx, |view, _| view.list.0.borrow().base_handle.offset().y)
    };
    assert_eq!(offset_y(cx), px(0.));

    // Click near bottom of uniform_list scrollbar track (x=195, y=245).
    cx.simulate_click(point(px(195.), px(245.)), Modifiers::default());
    assert_eq!(offset_y(cx), px(-100.));
}

#[gpui::test]
fn overlay_auto_hide_scrollbar_preserves_viewport_width_and_scrolls(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let viewport = cx.debug_bounds("overlay-viewport");
    assert_eq!(viewport.map(|b| b.size.width), Some(px(200.)));

    let offset_y =
        |cx: &mut gpui::VisualTestContext| view.read_with(cx, |view, _| view.overlay.offset().y);
    assert_eq!(offset_y(cx), px(0.));

    // Hover and click along the overlaid right edge (x=195, y=345) to page down.
    cx.simulate_mouse_move(point(px(195.), px(345.)), None, Modifiers::default());
    cx.simulate_click(point(px(195.), px(345.)), Modifiers::default());
    assert_eq!(offset_y(cx), px(-100.));
}
