//! Notes text geometry.

use gpui::{Bounds, EntityInputHandler, TestAppContext, point, px, size};
use pob_fixtures::DesktopFixture;

use super::open_notes;

#[gpui::test]
fn notes_use_one_point_four_times_the_font_size_for_line_spacing(cx: &mut TestAppContext) {
    let Ok(fixture) = DesktopFixture::new("notes_line_height") else {
        return;
    };
    let notes = open_notes(&fixture, cx);
    notes
        .area
        .update(notes.cx, |area, cx| area.set_text("One\nTwo", cx));
    notes.cx.run_until_parked();
    let bounds = Bounds::new(point(px(0.), px(0.)), size(px(400.), px(200.)));
    let spacing = notes.area.update_in(notes.cx, |area, window, cx| {
        let first = area.bounds_for_range(0..3, bounds, window, cx)?;
        let second = area.bounds_for_range(4..7, bounds, window, cx)?;
        Some(second.origin.y - first.origin.y)
    });
    assert!(spacing.is_some_and(|spacing| (spacing - px(22.4)).abs() < px(0.05)));
}
