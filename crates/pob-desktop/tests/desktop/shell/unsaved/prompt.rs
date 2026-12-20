//! The unsaved-changes prompt of a window close comes over every other dialog and takes the input.

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
use pob_desktop::DesktopApp;
use pob_desktop::tabs::tree::TreeTab;

use crate::shell::open_dirty_shell;
use crate::support::app::new_fixture;

/// Closes the window, and answers Cancel with a click on the prompt.
fn close_and_cancel(app: &Entity<DesktopApp>, visual: &mut VisualTestContext) {
    assert!(!visual.simulate_close(), "a dirty window asks first");
    visual.run_until_parked();
    assert!(app.read_with(visual, |app, _| app.is_unsaved_prompt_open()));
    let _ = visual.refresh();
    let cancel = visual.debug_bounds("unsaved-cancel");
    assert!(cancel.is_some(), "the prompt shows");
    if let Some(cancel) = cancel {
        visual.simulate_click(cancel.center(), Modifiers::default());
    }
    visual.run_until_parked();
    assert!(
        !app.read_with(visual, |app, _| app.is_unsaved_prompt_open()),
        "the prompt takes the click"
    );
}

#[gpui::test]
fn the_close_prompt_comes_over_builds_home_and_tab_dialogs(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("unsaved_prompt_on_top") else {
        return;
    };
    let (app, _, visual) = open_dirty_shell(&fixture, cx);

    app.update_in(visual, |app, window, cx| {
        app.open_builds_home(None, window, cx);
    });
    visual.run_until_parked();
    close_and_cancel(&app, visual);
    assert!(app.read_with(visual, |app, _| app.is_builds_home_open()));
    app.update(visual, DesktopApp::close_builds_home);
    visual.run_until_parked();

    let tree = app.read_with(visual, |app, _| app.tree_tab().clone());
    tree.update(visual, TreeTab::open_spec_manager);
    visual.run_until_parked();
    close_and_cancel(&app, visual);
    assert!(tree.read_with(visual, |tree, _| tree.has_open_modal()));
}
