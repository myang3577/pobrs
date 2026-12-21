//! GPUI tests for a Builds home page that stays open while the build is saved or the page opens
//! again.

use gpui::TestAppContext;
use pob_desktop::DesktopApp;
use pob_desktop::dialogs::save_as::SaveAsModal;
use pob_desktop::home::document_home::DocumentHome;
use pob_desktop::widgets::document_list::ListBanner;

use super::{open_builds_home, save_library, shell_with_cut_pinnacle_in_acts, visible_paths};
use crate::shell::{open_shell, write_both_games};
use crate::support::app::new_fixture;

#[gpui::test]
fn saving_while_the_home_is_open_reloads_its_list(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("builds_home_save_reload") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);

    save_library(&session, visual, &[], &["First"]);
    visual.run_until_parked();
    let Some(home) = open_builds_home(&app, visual) else {
        return;
    };
    assert_eq!(visible_paths(&home, visual), vec!["First".to_owned()]);

    // The header Save As and Mod+Shift+S run while the home is shown.
    app.update_in(visual, DesktopApp::open_save_as_dialog);
    visual.run_until_parked();
    let modal = app.read_with(visual, |a, _| a.save_as_modal());
    assert!(modal.is_some(), "the Save As dialog opens over the home");
    let Some(modal) = modal else {
        return;
    };
    modal.update(visual, |m, cx| m.set_name("Second", cx));
    modal.update(visual, SaveAsModal::submit_save);
    visual.run_until_parked();

    let mut paths = visible_paths(&home, visual);
    paths.sort();
    assert_eq!(paths, vec!["First".to_owned(), "Second".to_owned()]);
}

#[gpui::test]
fn opening_the_home_again_keeps_its_state_and_updates_the_banner(cx: &mut TestAppContext) {
    let Some((app, visual, home)) = shell_with_cut_pinnacle_in_acts("builds_home_reopen", cx)
    else {
        return;
    };

    let banner = ListBanner {
        is_error: true,
        message: "Could not load.".to_owned(),
    };
    app.update_in(visual, |a, window, cx| {
        a.open_builds_home(Some(banner), window, cx);
    });
    visual.run_until_parked();

    let reopened = app.read_with(visual, |a, _| a.builds_home());
    assert!(reopened.is_some(), "the Builds home page stays open");
    let Some(reopened) = reopened else {
        return;
    };
    assert_eq!(reopened.entity_id(), home.entity_id());
    assert_eq!(
        home.read_with(visual, |h, _| h.open_folder().to_owned()),
        "Acts"
    );
    assert!(home.read_with(visual, |h, _| h.has_clipboard()));
    assert!(home.read_with(visual, |h, _| {
        h.banner()
            .is_some_and(|b| b.is_error && b.message == "Could not load.")
    }));
}
