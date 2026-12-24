//! The header row at 1280 px (default window width) and narrower:
//! - At 1280 px the whole row fits with no horizontal scroll, no overlap, and the full build name
//!   "Unnamed build" and the class, ascendancy, and game labels (no truncation).
//! - At narrower windows, the build name truncates and the row scrolls sideways so every control
//!   is reachable.

use gpui::{
    Bounds, Entity, FontWeight, Pixels, ScrollDelta, ScrollEvent, TestAppContext, TextRun,
    VisualTestContext, font, point, px, size, white,
};
use pob_desktop::DesktopApp;
use rubigo::Theme;

use crate::shell::agents::{AgentWindow, open_agent_window};
use crate::support::app::{init_app, new_fixture, offline, write_both_games};

const BUILD_NAME: &str = "header-build-name";
const BUILD_NAME_TEXT: &str = "header-build-name-text";
const ROW: &str = "header-scroll";

/// The width of a compact select that its label cannot use: padding, gap, and chevron.
const SELECT_CHROME: Pixels = px(26.);

/// The header controls, from left to right.
const CONTROLS: [&str; 14] = [
    "header-game",
    "header-builds",
    "header-save",
    "header-save-as",
    "header-undo",
    "header-redo",
    BUILD_NAME,
    "point-summary",
    "header-level-mode",
    "header-level-field",
    "header-class",
    "header-ascendancy",
    "header-bloodline",
    "header-loadouts",
];

type TestResult = Result<(), Box<dyn std::error::Error>>;
type Check = fn(&Entity<DesktopApp>, &mut VisualTestContext) -> TestResult;

/// The bounds of the header row and its controls.
struct Header {
    row: Bounds<Pixels>,
    controls: Vec<(&'static str, Bounds<Pixels>)>,
}

impl Header {
    fn control(&self, name: &str) -> Bounds<Pixels> {
        self.controls
            .iter()
            .find_map(|(control, bounds)| (*control == name).then_some(*bounds))
            .unwrap_or_default()
    }

    /// Whether the row shows all of `bounds`.
    fn shows(&self, bounds: Bounds<Pixels>) -> bool {
        bounds.left() >= self.row.left() - px(0.5) && bounds.right() <= self.row.right() + px(0.5)
    }
}

fn settle(visual: &mut VisualTestContext) -> TestResult {
    visual.refresh()?;
    visual.run_until_parked();
    Ok(())
}

fn header(visual: &mut VisualTestContext) -> Result<Header, Box<dyn std::error::Error>> {
    settle(visual)?;
    let row = visual.debug_bounds(ROW).ok_or(ROW)?;
    let mut controls = Vec::new();
    for control in CONTROLS {
        controls.push((control, visual.debug_bounds(control).ok_or(control)?));
    }
    Ok(Header { row, controls })
}

fn resize(
    visual: &mut VisualTestContext,
    width: f32,
) -> Result<Header, Box<dyn std::error::Error>> {
    visual.simulate_resize(size(px(width), px(800.)));
    header(visual)
}

/// Scrolls the header row sideways by `dx` with a trackpad.
fn scroll_row(visual: &mut VisualTestContext, row: Bounds<Pixels>, dx: f32) -> TestResult {
    visual.simulate_event(ScrollEvent {
        position: row.center(),
        delta: ScrollDelta::Pixels(point(px(dx), px(0.))),
        ..ScrollEvent::default()
    });
    settle(visual)
}

fn assert_no_overlap(header: &Header, width: f32) {
    for (index, (a, a_bounds)) in header.controls.iter().enumerate() {
        for (b, b_bounds) in &header.controls[index + 1..] {
            assert!(
                !a_bounds.intersects(b_bounds),
                "{a} {a_bounds:?} covers {b} {b_bounds:?} at {width}"
            );
        }
    }
}

fn check_header(label: &str, check: Check, cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture(label) else {
        return;
    };
    let sessions = init_app(&fixture, write_both_games(&fixture), offline(), cx);
    let result = open_agent_window(&sessions, cx)
        .and_then(|AgentWindow { app, visual, .. }| check(&app, visual));
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn header_fits_at_1280px_without_scroll_or_truncating_unnamed_build(cx: &mut TestAppContext) {
    check_header("header_fits_1280", assert_fits_at_1280, cx);
}

fn assert_fits_at_1280(app: &Entity<DesktopApp>, visual: &mut VisualTestContext) -> TestResult {
    let layout = resize(visual, 1280.)?;
    assert_no_overlap(&layout, 1280.);

    let max_scroll = app.read_with(visual, |app, cx| {
        app.header().read(cx).scroll_handle().max_offset().x
    });
    assert_eq!(
        max_scroll,
        px(0.),
        "header must not scroll horizontally at 1280 px (max_offset.x = {max_scroll:?})"
    );
    for (control, bounds) in &layout.controls {
        assert!(
            layout.shows(*bounds),
            "{control} does not fit inside 1280 px header: {bounds:?} in {:?}",
            layout.row
        );
    }

    let name_bounds = visual
        .debug_bounds(BUILD_NAME_TEXT)
        .ok_or(BUILD_NAME_TEXT)?;
    let shaped_width = visual.update(|window, cx| {
        let mut text_font = font(Theme::get(cx).text.family.clone());
        text_font.weight = FontWeight::SEMIBOLD;
        let text = "Unnamed build";
        let run = TextRun {
            len: text.len(),
            font: text_font,
            color: white(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        window
            .text_system()
            .shape_line(text.into(), px(14.), &[run], None)
            .width
    });
    assert!(
        name_bounds.size.width + px(0.5) >= shaped_width,
        "\"Unnamed build\" truncated at 1280 px: box {:?} < text {shaped_width:?}; controls: {:?}",
        name_bounds.size.width,
        layout
            .controls
            .iter()
            .map(|(name, b)| (*name, f32::from(b.size.width)))
            .collect::<Vec<_>>()
    );

    // The test text system gives every glyph a fixed advance, so these are the Barlow widths at
    // 14 px (from `Barlow-Regular.ttf`). Each label must show whole, not end in an ellipsis.
    for (control, label, text_width) in [
        ("header-class", "Marauder", 57.1),
        ("header-ascendancy", "Elementalist", 76.6),
        ("header-game", "PoE 2", 34.7),
    ] {
        let text_area = f32::from(layout.control(control).size.width - SELECT_CHROME);
        assert!(
            text_area >= text_width,
            "\"{label}\" truncated in {control} at 1280 px: text area {text_area} < text {text_width}"
        );
    }
    Ok(())
}

#[gpui::test]
fn narrower_windows_truncate_build_name_and_scroll_sideways(cx: &mut TestAppContext) {
    check_header("header_narrow_scroll", assert_narrow_scrolls, cx);
}

fn assert_narrow_scrolls(app: &Entity<DesktopApp>, visual: &mut VisualTestContext) -> TestResult {
    let wide = resize(visual, 1280.)?;
    let full_name = wide.control(BUILD_NAME).size.width;

    let start = resize(visual, 1000.)?;
    assert_no_overlap(&start, 1000.);
    assert!(
        start.control(BUILD_NAME).size.width < full_name,
        "build name truncates in a narrower window"
    );
    let max_scroll = app.read_with(visual, |app, cx| {
        app.header().read(cx).scroll_handle().max_offset().x
    });
    assert!(
        max_scroll > px(0.),
        "narrow header scrolls sideways as a fallback"
    );

    scroll_row(visual, start.row, -10_000.)?;
    let end = header(visual)?;
    for (control, bounds) in &start.controls {
        assert!(
            start.shows(*bounds) || end.shows(end.control(control)),
            "{control} cannot show at 1000 px: {bounds:?} in {:?}",
            start.row
        );
    }
    scroll_row(visual, end.row, 10_000.)
}
