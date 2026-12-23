//! Wheel and key behaviors of [`ScrollArea`] viewports.

use std::time::Duration;

use gpui::{
    Context, Entity, FocusHandle, IntoElement, Modifiers, Pixels, Point, Render, ScrollDelta,
    ScrollEvent, ScrollHandle, TestAppContext, VisualTestContext, Window, div, point, prelude::*,
    px,
};
use rubigo::{ScrollArea, ScrollAxes, ScrollKeys};

/// A 200 x 100 viewport over 800 x 1000 content at the window origin.
struct Pane {
    axes: ScrollAxes,
    handle: ScrollHandle,
    focus: FocusHandle,
    control: FocusHandle,
}

impl Render for Pane {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .scroll_area("pane", self.axes, &self.handle)
            .scroll_keys(&self.focus, &self.handle)
            .w(px(200.))
            .h(px(100.))
            .child(
                div()
                    .track_focus(&self.control)
                    .w(px(800.))
                    .h(px(1000.))
                    .flex_none(),
            )
    }
}

fn open(axes: ScrollAxes, cx: &mut TestAppContext) -> (Entity<Pane>, &mut VisualTestContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (view, cx) = cx.add_window_view(|_, cx| Pane {
        axes,
        handle: ScrollHandle::new(),
        focus: cx.focus_handle(),
        control: cx.focus_handle(),
    });
    cx.run_until_parked();
    (view, cx)
}

fn offset(view: &Entity<Pane>, cx: &mut VisualTestContext) -> Point<Pixels> {
    view.read_with(cx, |pane, _| pane.handle.offset())
}

fn wheel(delta: ScrollDelta, modifiers: Modifiers, cx: &mut VisualTestContext) {
    cx.simulate_event(ScrollEvent {
        position: point(px(50.), px(50.)),
        delta,
        modifiers,
        ..ScrollEvent::default()
    });
}

/// Advances the clock by `elapsed` and draws a frame, as the platform frame source would.
fn draw_frame_after(elapsed: Duration, cx: &mut VisualTestContext) {
    cx.executor().advance_clock(elapsed);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

/// Draws frames until the glide of a notched wheel step ends.
fn finish_glide(cx: &mut VisualTestContext) {
    for _ in 0..10 {
        draw_frame_after(Duration::from_millis(20), cx);
    }
}

/// Returns the offset that `lines` notches give with reduced motion, then scrolls back to the
/// top and turns motion back on.
fn reduced_motion_offset(
    lines: f32,
    view: &Entity<Pane>,
    cx: &mut VisualTestContext,
) -> Point<Pixels> {
    cx.update(|_, cx| cx.set_reduce_motion(true));
    notch(lines, cx);
    cx.run_until_parked();
    let jumped = offset(view, cx);
    view.update(cx, |pane, _| pane.handle.set_offset(Point::default()));
    cx.update(|window, cx| {
        cx.set_reduce_motion(false);
        window.refresh();
    });
    cx.run_until_parked();
    jumped
}

fn notch(lines: f32, cx: &mut VisualTestContext) {
    wheel(
        ScrollDelta::Lines(point(0., lines)),
        Modifiers::default(),
        cx,
    );
}

fn pixels(y: f32, modifiers: Modifiers, cx: &mut VisualTestContext) {
    wheel(ScrollDelta::Pixels(point(px(0.), px(y))), modifiers, cx);
}

#[gpui::test]
fn notched_wheel_glides_to_the_same_offset_as_reduced_motion(cx: &mut TestAppContext) {
    let (view, cx) = open(ScrollAxes::Vertical, cx);
    let jumped = reduced_motion_offset(-3., &view, cx);
    assert!(jumped.y < px(0.));

    notch(-3., cx);
    assert_eq!(offset(&view, cx), Point::default());

    draw_frame_after(Duration::from_millis(40), cx);
    let midway = offset(&view, cx).y;
    assert!(midway < px(0.) && midway > jumped.y, "{midway:?}");

    finish_glide(cx);
    assert_eq!(offset(&view, cx), jumped);
}

#[gpui::test]
fn notched_wheel_steps_add_up_during_a_glide(cx: &mut TestAppContext) {
    let (view, cx) = open(ScrollAxes::Vertical, cx);
    let step = reduced_motion_offset(-2., &view, cx).y;

    notch(-2., cx);
    notch(-2., cx);
    finish_glide(cx);
    assert_eq!(offset(&view, cx).y, step * 2.);
}

#[gpui::test]
fn fast_notched_wheel_steps_keep_the_glide_moving(cx: &mut TestAppContext) {
    let (view, cx) = open(ScrollAxes::Vertical, cx);

    notch(-2., cx);
    draw_frame_after(Duration::from_millis(10), cx);
    let after_first = offset(&view, cx).y;

    // The next notch arrives between frames.
    cx.executor().advance_clock(Duration::from_millis(10));
    notch(-2., cx);
    draw_frame_after(Duration::from_millis(2), cx);
    let after_second = offset(&view, cx).y;

    let first_move = -after_first;
    let second_move = after_first - after_second;
    assert!(
        second_move >= first_move,
        "first frame moved {first_move:?}, second frame moved {second_move:?}"
    );
}

#[gpui::test]
fn trackpad_scroll_applies_at_once(cx: &mut TestAppContext) {
    let (view, cx) = open(ScrollAxes::Vertical, cx);
    pixels(-40., Modifiers::default(), cx);
    assert_eq!(offset(&view, cx), point(px(0.), px(-40.)));
}

#[gpui::test]
fn shift_wheel_scrolls_a_two_axis_area_horizontally(cx: &mut TestAppContext) {
    let (view, cx) = open(ScrollAxes::Both, cx);
    pixels(-40., Modifiers::shift(), cx);
    assert_eq!(offset(&view, cx), point(px(-40.), px(0.)));

    pixels(-40., Modifiers::default(), cx);
    assert_eq!(offset(&view, cx), point(px(-40.), px(-40.)));
}

#[gpui::test]
fn wheel_stops_at_the_scroll_range(cx: &mut TestAppContext) {
    let (view, cx) = open(ScrollAxes::Vertical, cx);
    pixels(-5000., Modifiers::default(), cx);
    assert_eq!(offset(&view, cx), point(px(0.), px(-900.)));
}

#[gpui::test]
fn focused_pane_scrolls_by_page_keys(cx: &mut TestAppContext) {
    let (view, cx) = open(ScrollAxes::Vertical, cx);
    cx.update(|window, cx| {
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
    });
    cx.simulate_keystrokes("pagedown");
    assert_eq!(offset(&view, cx).y, px(-100.));
    cx.simulate_keystrokes("space");
    assert_eq!(offset(&view, cx).y, px(-200.));
    cx.simulate_keystrokes("shift-space");
    assert_eq!(offset(&view, cx).y, px(-100.));
    cx.simulate_keystrokes("end");
    assert_eq!(offset(&view, cx).y, px(-900.));
    cx.simulate_keystrokes("pageup");
    assert_eq!(offset(&view, cx).y, px(-800.));
    cx.simulate_keystrokes("home");
    assert_eq!(offset(&view, cx).y, px(0.));
}

#[gpui::test]
fn space_stays_with_a_focused_control_in_the_pane(cx: &mut TestAppContext) {
    let (view, cx) = open(ScrollAxes::Vertical, cx);
    cx.update(|window, cx| {
        let control = view.read(cx).control.clone();
        window.focus(&control, cx);
    });
    cx.simulate_keystrokes("space");
    assert_eq!(offset(&view, cx).y, px(0.));
    cx.simulate_keystrokes("pagedown");
    assert_eq!(offset(&view, cx).y, px(-100.));
}

/// A 200 x 100 vertical list over 1000 pixels of rows, in a 300 x 300 page over 900 x 900 content.
struct Nested {
    page: ScrollHandle,
    list: ScrollHandle,
    list_height: Pixels,
}

impl Render for Nested {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let rows = div().h(self.list_height).flex_none();
        div()
            .scroll_area("page", ScrollAxes::Both, &self.page)
            .w(px(300.))
            .h(px(300.))
            .child(
                div().w(px(900.)).h(px(900.)).flex_none().child(
                    div()
                        .scroll_area("list", ScrollAxes::Vertical, &self.list)
                        .w(px(200.))
                        .h(px(100.))
                        .child(rows),
                ),
            )
    }
}

/// The offsets of the page and the list after a trackpad scroll by `delta` over the list.
fn nested_offsets(
    list_height: f32,
    delta: Point<Pixels>,
    cx: &mut TestAppContext,
) -> (Point<Pixels>, Point<Pixels>) {
    assert!(cx.update(rubigo::init).is_ok());
    let (view, cx) = cx.add_window_view(|_, _| Nested {
        page: ScrollHandle::new(),
        list: ScrollHandle::new(),
        list_height: px(list_height),
    });
    cx.run_until_parked();
    // The second step starts at the end of the list when the first one reaches it.
    for _ in 0..2 {
        wheel(ScrollDelta::Pixels(delta), Modifiers::default(), cx);
        cx.run_until_parked();
    }
    view.read_with(cx, |nested, _| (nested.page.offset(), nested.list.offset()))
}

#[gpui::test]
fn a_list_keeps_the_wheel_from_its_page_at_its_end_too(cx: &mut TestAppContext) {
    let (page, list) = nested_offsets(1000., point(px(0.), px(-600.)), cx);
    assert_eq!(list, point(px(0.), px(-900.)));
    assert_eq!(page, Point::default());
}

#[gpui::test]
fn the_wheel_over_a_list_that_fits_scrolls_the_page(cx: &mut TestAppContext) {
    let (page, _) = nested_offsets(50., point(px(0.), px(-40.)), cx);
    assert_eq!(page, point(px(0.), px(-80.)));
}

#[gpui::test]
fn a_sideways_scroll_over_a_list_scrolls_the_page(cx: &mut TestAppContext) {
    let (page, _) = nested_offsets(1000., point(px(-40.), px(0.)), cx);
    assert_eq!(page, point(px(-80.), px(0.)));
}
