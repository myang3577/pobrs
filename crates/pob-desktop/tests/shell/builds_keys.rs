//! The keys of the `Saved builds` list: Mod+F focuses the search, and Delete or Backspace asks to
//! delete the selected build.

use gpui::{Modifiers, TestAppContext, VisualTestContext};

use crate::builds::{open_builds_modal, save_library};
use crate::support::new_fixture;
use crate::{open_shell, write_both_games};

/// Clicks the first row of the list, which gives the list the focus.
fn click_first_row(visual: &mut VisualTestContext) {
    let row = visual.debug_bounds("builds-row-0");
    assert!(row.is_some(), "the first row should have painted bounds");
    if let Some(row) = row {
        visual.simulate_click(row.center(), Modifiers::default());
    }
    visual.run_until_parked();
}

#[gpui::test]
fn mod_f_in_the_build_list_focuses_the_search(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("builds_mod_f") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);
    save_library(&session, visual, &[], &["Alpha", "Beta"]);
    visual.run_until_parked();
    let Some(modal) = open_builds_modal(&app, visual) else {
        return;
    };
    click_first_row(visual);

    let find = if cfg!(target_os = "macos") {
        "cmd-f"
    } else {
        "ctrl-f"
    };
    visual.simulate_keystrokes(find);
    visual.simulate_input("Beta");
    visual.run_until_parked();

    let paths: Vec<String> = modal.read_with(visual, |m, _| {
        m.visible_rows().into_iter().map(|row| row.path).collect()
    });
    assert_eq!(paths, vec!["Beta".to_owned()], "the search takes the text");
}

#[gpui::test]
fn delete_and_backspace_ask_to_delete_the_selected_build(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("builds_delete_keys") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);
    save_library(&session, visual, &[], &["Alpha"]);
    visual.run_until_parked();
    let Some(modal) = open_builds_modal(&app, visual) else {
        return;
    };

    for key in ["delete", "backspace"] {
        click_first_row(visual);
        visual.simulate_keystrokes(key);
        visual.run_until_parked();
        assert_eq!(
            modal.read_with(visual, |m, _| m.pending_label()),
            Some("Confirm Delete"),
            "{key} asks to delete the build"
        );
        modal.update_in(
            visual,
            pob_desktop::dialogs::builds::BuildsModal::cancel_pending,
        );
        visual.run_until_parked();
        assert!(modal.read_with(visual, |m, _| m.pending_label().is_none()));
    }
}
