//! Lists that scroll the row that the keys select into view.

use gpui::{Modifiers, VisualTestContext};

/// Clicks `first`, presses `key` `count` times, and checks that the row `last` is inside the
/// `height` of the list below the first row.
pub(crate) fn assert_keys_scroll_to(
    visual: &mut VisualTestContext,
    (first, last): (&'static str, &'static str),
    key: &str,
    count: usize,
    height: f32,
) {
    let top = visual.debug_bounds(first);
    assert!(top.is_some(), "{first} shows");
    let top = top.unwrap_or_default();
    visual.simulate_click(top.center(), Modifiers::default());
    for _ in 0..count {
        visual.simulate_keystrokes(key);
    }
    visual.run_until_parked();
    let _ = visual.refresh();
    let row = visual.debug_bounds(last);
    assert!(row.is_some(), "{last} shows");
    let bottom = row.unwrap_or_default().bottom();
    assert!(
        f32::from(bottom) <= f32::from(top.top()) + height,
        "{last} ends at {bottom:?}, below the list"
    );
}
