//! The help of the shell: the tooltips of the header and rail buttons, and the About list of
//! the keys.

use std::time::Duration;

use gpui::{Modifiers, TestAppContext, VisualTestContext};
use pob_desktop::actions::ToggleAbout;
use pob_desktop::dialogs::about::RELEASES_URL;

use super::{open_shell, write_both_games};
use crate::support::app::new_fixture;

/// Whether resting the pointer on the button `id` shows the tooltip with the debug selector
/// `tooltip`: `tooltip-` and its text.
fn shows_tooltip(id: &'static str, tooltip: &'static str, visual: &mut VisualTestContext) -> bool {
    let bounds = visual.debug_bounds(id);
    assert!(bounds.is_some(), "{id} shows");
    if let Some(bounds) = bounds {
        visual.simulate_mouse_move(bounds.center(), None, Modifiers::none());
    }
    visual.executor().advance_clock(Duration::from_secs(1));
    visual.run_until_parked();
    visual.debug_bounds(tooltip).is_some()
}

#[gpui::test]
fn the_header_and_rail_buttons_have_tooltips(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("help_tooltips") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (_app, _session, visual) = open_shell(&fixture, data_dir, cx);
    let [save, undo, redo] = if cfg!(target_os = "macos") {
        [
            "tooltip-Save build (⌘S)",
            "tooltip-Undo (⌘Z)",
            "tooltip-Redo (⇧⌘Z)",
        ]
    } else {
        [
            "tooltip-Save build (Ctrl+S)",
            "tooltip-Undo (Ctrl+Z)",
            "tooltip-Redo (Ctrl+Shift+Z)",
        ]
    };
    let tooltips = [
        ("header-save", save),
        ("header-undo", undo),
        ("header-redo", redo),
        (
            "header-share",
            "tooltip-Copy a code or link, or save a file",
        ),
        ("rail-about", "tooltip-About pobrs"),
    ];
    for (id, tooltip) in tooltips {
        assert!(shows_tooltip(id, tooltip, visual), "{id} shows {tooltip}");
    }
}

#[gpui::test]
fn about_lists_every_key_of_the_app_and_links_the_release_notes(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("help_about") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (_app, _session, visual) = open_shell(&fixture, data_dir, cx);
    visual.dispatch_action(ToggleAbout);
    visual.run_until_parked();
    assert!(visual.debug_bounds("about-shortcut-24").is_some());
    assert!(visual.debug_bounds("about-shortcut-25").is_none());
    let releases = visual.debug_bounds("about-releases");
    assert!(releases.is_some());
    if let Some(bounds) = releases {
        visual.simulate_click(bounds.center(), Modifiers::none());
    }
    assert_eq!(visual.opened_url().as_deref(), Some(RELEASES_URL));
}
