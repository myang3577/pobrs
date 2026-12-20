//! The header row at the default window width and narrower: each control keeps its width and no
//! control covers another. The agent label shrinks first and hides when it has no room, then the
//! build name ends in an ellipsis, and then the row scrolls sideways.

use gpui::{
    Bounds, Pixels, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, point, px, size,
};

use pob_session::BuildSession;

use crate::agents::{AgentWindow, notify_agent_change, open_agent_window};
use crate::support::{init_app, new_fixture, write_both_games};

const LABEL: &str = "header-agent-activity";
const BUILD_NAME: &str = "header-build-name";
const ROW: &str = "header-scroll";

/// The header controls, from left to right.
const CONTROLS: [&str; 15] = [
    "game-poe1",
    "game-poe2",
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

const LONG_LABEL: &str = "Allocate 24 passive nodes on the path to Resolute Technique, then equip \
    the two-handed axe of the clipboard and set the level of the main skill gem to 21";

type TestResult = Result<(), Box<dyn std::error::Error>>;
type Check = fn(&mut VisualTestContext, &BuildSession) -> TestResult;

/// The bounds of the header row, its controls, and the agent label if it shows.
struct Header {
    row: Bounds<Pixels>,
    controls: Vec<(&'static str, Bounds<Pixels>)>,
    label: Option<Bounds<Pixels>>,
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

/// Draws the window until the header no longer changes, as the label shows or hides one frame
/// after the row measures its space.
fn settle(visual: &mut VisualTestContext) -> TestResult {
    for _ in 0..2 {
        visual.refresh()?;
        visual.run_until_parked();
    }
    Ok(())
}

fn header(visual: &mut VisualTestContext) -> Result<Header, Box<dyn std::error::Error>> {
    settle(visual)?;
    let row = visual.debug_bounds(ROW).ok_or(ROW)?;
    let mut controls = Vec::new();
    for control in CONTROLS {
        controls.push((control, visual.debug_bounds(control).ok_or(control)?));
    }
    let label = visual.debug_bounds(LABEL);
    Ok(Header {
        row,
        controls,
        label,
    })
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

/// Asserts that no control covers another and that the row shows each control at its start or
/// after a scroll to its end.
fn assert_controls_reachable(visual: &mut VisualTestContext, width: f32) -> TestResult {
    let start = resize(visual, width)?;
    let mut items = start.controls.clone();
    items.extend(start.label.map(|label| (LABEL, label)));
    for (index, (a, a_bounds)) in items.iter().enumerate() {
        for (b, b_bounds) in &items[index + 1..] {
            assert!(
                !a_bounds.intersects(b_bounds),
                "{a} {a_bounds:?} covers {b} {b_bounds:?} at {width}"
            );
        }
    }
    scroll_row(visual, start.row, -10_000.)?;
    let end = header(visual)?;
    for (control, bounds) in &start.controls {
        assert!(
            start.shows(*bounds) || end.shows(end.control(control)),
            "{control} cannot show at {width}: {bounds:?} in {:?}",
            start.row
        );
    }
    scroll_row(visual, end.row, 10_000.)
}

/// Runs `check` on a window with a new build that the fixture `label` holds.
fn check_header(label: &str, check: Check, cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture(label) else {
        return;
    };
    let sessions = init_app(&fixture, write_both_games(&fixture), cx);
    let result = open_agent_window(&sessions, cx).and_then(
        |AgentWindow {
             visual, session, ..
         }| check(visual, &session),
    );
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn every_header_control_shows_at_the_default_width_and_narrower(cx: &mut TestAppContext) {
    check_header("header_reachable", all_controls_reachable, cx);
}

fn all_controls_reachable(visual: &mut VisualTestContext, session: &BuildSession) -> TestResult {
    for width in [1280., 1000.] {
        assert_controls_reachable(visual, width)?;
    }
    notify_agent_change(session, LONG_LABEL);
    visual.run_until_parked();
    for width in [1280., 1000.] {
        assert_controls_reachable(visual, width)?;
    }
    Ok(())
}

#[gpui::test]
fn the_agent_label_hides_before_the_build_name_ends_in_an_ellipsis(cx: &mut TestAppContext) {
    check_header("header_label_first", label_hides_first, cx);
}

fn label_hides_first(visual: &mut VisualTestContext, session: &BuildSession) -> TestResult {
    notify_agent_change(session, LONG_LABEL);
    visual.run_until_parked();
    let wide = resize(visual, 3000.)?;
    let full_name = wide.control(BUILD_NAME).size.width;
    let label = wide.label.ok_or("the label shows in a wide window")?;
    assert_eq!(
        label.size.width,
        px(280.),
        "a long label ends in an ellipsis"
    );

    let (mut label_hid, mut name_shrank) = (false, false);
    for step in 0..60_u16 {
        let width = 3000. - f32::from(step) * 40.;
        let header = resize(visual, width)?;
        let name = header.control(BUILD_NAME).size.width;
        if let Some(label) = header.label {
            assert!(label.size.width >= px(120.), "{label:?} at {width}");
            assert_eq!(name, full_name, "the name keeps its width at {width}");
        } else {
            label_hid = true;
        }
        if name < full_name {
            assert!(header.label.is_none(), "the label shows at {width}");
            name_shrank = true;
        }
    }
    assert!(
        label_hid && name_shrank,
        "the label hides and the name shrinks"
    );
    Ok(())
}
