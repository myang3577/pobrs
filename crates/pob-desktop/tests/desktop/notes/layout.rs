//! Notes text geometry.

use gpui::{Bounds, EntityInputHandler, TestAppContext, point, px, size};

use super::open_notes;
use crate::support::app::new_fixture;

#[gpui::test]
fn notes_use_one_point_four_times_the_font_size_for_line_spacing(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("notes_line_height") else {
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

#[gpui::test]
fn the_text_column_stays_readable_at_each_window_width(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("notes_column_width") else {
        return;
    };
    let notes = open_notes(&fixture, cx);
    for width in [900., 1280., 2200.] {
        notes.cx.simulate_resize(size(px(width), px(800.)));
        notes.cx.run_until_parked();
        let column = notes.cx.debug_bounds("notes-column");
        assert!(
            column
                .is_some_and(|column| column.size.width <= px(860.) && column.right() <= px(width)),
            "the column at {width} px"
        );
        for control in ["Normal", "Default", "notes-toggle-codes", "notes-read"] {
            let bounds = notes.cx.debug_bounds(control);
            assert!(
                column.zip(bounds).is_some_and(|(column, bounds)| {
                    column.left() <= bounds.left() && bounds.right() <= column.right()
                }),
                "{control} is in the column at {width} px"
            );
        }
    }
}
