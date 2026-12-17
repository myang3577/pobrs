//! Text areas without soft wrap: horizontal scroll, hit testing, IME bounds, and one-row height.

use gpui::{
    AppContext, Bounds, Context, Entity, EntityInputHandler, IntoElement, Modifiers, Pixels,
    Render, TestAppContext, VisualTestContext, Window, div, point, prelude::*, px, size,
};
use rubigo::{TextArea, Theme};

use super::{focus, open_sized, scroll_y, selection, text};

fn scroll_x(area: &Entity<TextArea>, cx: &mut VisualTestContext) -> Pixels {
    area.read_with(cx, |area, _| -area.scroll_handle().offset().x)
}

#[gpui::test]
fn long_line_keeps_one_row_and_scrolls_caret_into_view(cx: &mut TestAppContext) {
    let (_, area, cx) = open_sized(px(180.), px(96.), cx);
    let line = "word ".repeat(60);
    let end = line.len();
    area.update(cx, |area, cx| {
        area.set_soft_wrap(false, cx);
        area.set_text(line.clone(), cx);
    });
    cx.run_until_parked();

    // The caret at the end of the long line scrolls into view horizontally.
    area.update_in(cx, |area, window, cx| {
        area.set_selection(end..end, window, cx);
    });
    cx.run_until_parked();
    let scrolled = scroll_x(&area, cx);
    assert!(scrolled > px(800.), "scroll x is {scrolled:?}");
    assert_eq!(scroll_y(&area, cx), px(0.));

    // Hit testing adds the scroll offset: a click near the left edge lands near the end.
    cx.simulate_click(point(px(20.), px(16.)), Modifiers::default());
    let clicked = selection(&area, cx).start;
    assert!(clicked > end / 2, "clicked offset {clicked}");

    // IME bounds of the last character are inside the scrolled viewport.
    let fallback = Bounds::new(point(px(0.), px(0.)), size(px(180.), px(96.)));
    let bounds = area.update_in(cx, |area, window, cx| {
        area.bounds_for_range(end - 1..end, fallback, window, cx)
    });
    assert!(bounds.is_some_and(|bounds| bounds.left() > px(0.) && bounds.right() < px(180.)));

    // One visual row: Home goes to the start of the logical line and scrolls back.
    cx.simulate_keystrokes("home");
    assert_eq!(selection(&area, cx), 0..0);
    assert_eq!(scroll_x(&area, cx), px(0.));

    // Turning soft wrap back on wraps the line and drops the horizontal scroll.
    area.update_in(cx, |area, window, cx| {
        area.set_selection(end..end, window, cx);
        area.set_soft_wrap(true, cx);
    });
    cx.run_until_parked();
    assert_eq!(scroll_x(&area, cx), px(0.));
    assert!(scroll_y(&area, cx) > px(0.));
    assert_eq!(text(&area, cx), line);
}

struct OneRow {
    area: Entity<TextArea>,
}

impl Render for OneRow {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(200.)).child(self.area.clone())
    }
}

#[gpui::test]
fn one_row_area_keeps_its_height_and_scrolls_pasted_lines(cx: &mut TestAppContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (view, cx) = cx.add_window_view(|window, cx| OneRow {
        area: cx.new(|cx| TextArea::new(window, cx).soft_wrap(false).rows(1)),
    });
    let area = view.read_with(cx, |view, _| view.area.clone());
    cx.update(|window, _| window.activate_window());
    focus(&area, cx);

    let expected_height = cx.update(|_, cx| {
        let theme = Theme::get(cx);
        (theme.text.size * theme.text.line_height + theme.space.md * 2.).ceil()
    });

    // One line fits without a vertical scroll range.
    cx.simulate_input("<Document>");
    cx.run_until_parked();
    let max_offset = area.read_with(cx, |area, _| area.scroll_handle().max_offset());
    assert_eq!(max_offset.y, px(0.));

    cx.simulate_keystrokes("enter");
    cx.simulate_input("<Entry name=\"alpha\" kind=\"sample\" value=\"42\" note=\"long line\"/>");
    cx.run_until_parked();

    let viewport = area.read_with(cx, |area, _| area.scroll_handle().bounds());
    assert_eq!(viewport.size.height, expected_height);
    assert!(scroll_y(&area, cx) > px(0.));
    assert!(scroll_x(&area, cx) > px(0.));
}
