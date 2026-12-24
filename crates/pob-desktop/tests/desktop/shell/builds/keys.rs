//! The keys of the cards of the Builds page: Mod+F focuses the search, and Delete or Backspace asks
//! to delete the selected build.

use gpui::{Modifiers, TestAppContext, VisualTestContext};
use pob_desktop::home::builds::BuildsHome;
use pob_desktop::home::document_home::DocumentHome;

use super::{open_builds_home, save_library, secondary_key, visible_paths};
use crate::shell::{open_shell, write_both_games};
use crate::support::app::new_fixture;

/// Clicks the first card, which gives the cards the focus.
fn click_first_card(visual: &mut VisualTestContext) {
    let card = visual.debug_bounds("builds-card-0");
    assert!(card.is_some(), "the first card should have painted bounds");
    if let Some(card) = card {
        visual.simulate_click(card.center(), Modifiers::default());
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
    let Some(home) = open_builds_home(&app, visual) else {
        return;
    };
    click_first_card(visual);

    visual.simulate_keystrokes(&secondary_key("f"));
    visual.simulate_input("Beta");
    visual.run_until_parked();

    let paths = visible_paths(&home, visual);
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
    let Some(home) = open_builds_home(&app, visual) else {
        return;
    };

    for key in ["delete", "backspace"] {
        click_first_card(visual);
        visual.simulate_keystrokes(key);
        visual.run_until_parked();
        assert_eq!(
            home.read_with(visual, |h, _| h.pending_label()),
            Some("Confirm Delete".to_owned()),
            "{key} asks to delete the build"
        );
        home.update_in(visual, BuildsHome::cancel_pending);
        visual.run_until_parked();
        assert!(home.read_with(visual, |h, _| h.pending_label().is_none()));
    }
}
