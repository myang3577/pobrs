//! The help of the shell: the tooltips of the header and sidebar buttons, and the About list of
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
fn the_header_and_sidebar_buttons_have_tooltips(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("help_tooltips") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (_app, _session, visual) = open_shell(&fixture, data_dir, cx);
    let tooltips = [
        ("header-builds", "tooltip-Builds home page"),
        ("header-save", "tooltip-Save build (Ctrl/Cmd+S)"),
        ("header-undo", "tooltip-Undo (Ctrl/Cmd+Z)"),
        ("header-redo", "tooltip-Redo (Ctrl/Cmd+Shift+Z)"),
        (
            "header-poe-ninja",
            "tooltip-Find similar builds on poe.ninja",
        ),
        (
            "header-level-mode",
            "tooltip-Automatically matches your character level to your allocated passive points.",
        ),
        ("sidebar-about", "tooltip-About pobrs"),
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
    assert!(visual.debug_bounds("about-shortcut-21").is_some());
    assert!(visual.debug_bounds("about-shortcut-22").is_none());
    let releases = visual.debug_bounds("about-releases");
    assert!(releases.is_some());
    if let Some(bounds) = releases {
        visual.simulate_click(bounds.center(), Modifiers::none());
    }
    assert_eq!(visual.opened_url().as_deref(), Some(RELEASES_URL));
}
