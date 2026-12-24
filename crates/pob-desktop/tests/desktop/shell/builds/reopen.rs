//! GPUI tests for a Builds home page that stays open while the build is saved or the page opens
//! again.

use gpui::{TestAppContext, VisualTestContext};
use pob_core::Game;
use pob_desktop::dialogs::save_as::SaveAsModal;
use pob_desktop::home::document_home::DocumentHome;
use pob_desktop::widgets::document_list::ListBanner;
use pob_desktop::{DesktopApp, StartupBuild, windows};

use super::{open_builds_home, save_library, shell_with_cut_pinnacle_in_acts, visible_paths};
use crate::shell::{open_shell, seed_saved_build, write_both_games};
use crate::support::app::{free_after_test, init_app, new_fixture, offline};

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

#[gpui::test]
fn the_home_that_opens_at_startup_stays_when_the_last_build_is_of_the_other_game(
    cx: &mut TestAppContext,
) {
    let Some(fixture) = new_fixture("builds_home_startup") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    seed_saved_build(&fixture, &data_dir, Game::Poe2, Some(77), "Saved Witch");
    let _sessions = init_app(&fixture, data_dir, offline(), cx);
    let opening = cx.update(|cx| windows::open_window(Game::Poe1, StartupBuild::LastBuild, cx));
    let Ok(window) = cx.foreground_executor().block_test(opening) else {
        unreachable!("the window opens");
    };
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    let Ok(app) = window.root(&mut visual) else {
        unreachable!("the window is open");
    };
    let game = |visual: &VisualTestContext| {
        app.read_with(visual, |app, cx| app.session().read(cx).active_game())
    };
    assert_eq!(game(&visual), Game::Poe1, "the last build still loads");
    app.update_in(&mut visual, |app, window, cx| {
        app.open_builds_home(None, window, cx);
    });
    visual.run_until_parked();
    free_after_test(&visual);
    assert_eq!(game(&visual), Game::Poe2);
    assert!(app.read_with(&visual, |app, _| app.is_builds_home_open()));
}
