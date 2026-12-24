//! The header row fits in a narrow window: no control covers another one or leaves the row.

use gpui::{Bounds, Pixels, TestAppContext, VisualTestContext, px, size};

use crate::shell::{open_shell, write_both_games};
use crate::support::app::new_fixture;

/// The header controls, from left to right.
const CONTROLS: [&str; 7] = [
    "header-build-name",
    "header-undo",
    "header-redo",
    "header-find",
    "header-agent",
    "header-share",
    "header-save",
];

fn bounds(selector: &'static str, visual: &mut VisualTestContext) -> Bounds<Pixels> {
    let bounds = visual.debug_bounds(selector);
    assert!(bounds.is_some(), "{selector} shows");
    bounds.unwrap_or_default()
}

#[gpui::test]
fn the_header_fits_in_every_window_width(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("header_fits") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (_, _, visual) = open_shell(&fixture, data_dir, cx);
    for width in [900., 1280., 1920.] {
        visual.simulate_resize(size(px(width), px(800.)));
        assert!(visual.refresh().is_ok());
        visual.run_until_parked();
        let row = bounds("header", visual);
        let controls = CONTROLS.map(|control| bounds(control, visual));
        for pair in controls.windows(2) {
            assert!(
                pair[0].right() <= pair[1].left(),
                "{pair:?} overlap at {width}"
            );
        }
        assert!(controls[0].left() >= row.left(), "at {width}");
        assert!(controls[6].right() <= row.right(), "at {width}");
    }
}
