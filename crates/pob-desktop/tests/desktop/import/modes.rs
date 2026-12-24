//! Import modes: a new build and a comparison. `parts` has the import into the open build.

use gpui::TestAppContext;
use pob_core::Game;
use pob_desktop::home::builds::import::mode::ImportMode;

use super::{OTHER_XML, POE2_XML, compared_labels, enter_code, notice, open_import, press_enter};
use crate::support::app::new_fixture;
use pob_desktop::home::builds::import::ImportPanel;
use pob_desktop::{DesktopApp, TabId};

#[gpui::test]
fn adds_a_comparison_without_a_change_of_the_build(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_mode_compare") else {
        return;
    };
    let (app, session, tab, cx) = open_import(&fixture, cx);
    let before = session.read_with(cx, |session, _| session.build().map(|b| b.level));
    tab.update(cx, |tab, cx| tab.choose_mode(ImportMode::Compare, cx));
    enter_code(&tab, OTHER_XML, cx);
    press_enter(&tab, cx);

    assert_eq!(compared_labels(&session, cx), ["Imported comparison"]);
    assert_eq!(
        session.read_with(cx, |session, _| session.build().map(|b| b.level)),
        before
    );
    assert_eq!(
        app.read_with(cx, |app, _| app.active_tab()),
        Some(TabId::Compare),
        "the Compare page opens after an import to compare"
    );
    let shown = app.read_with(cx, |app, cx| {
        let model = app.compare_tab().read(cx).model().read(cx);
        model.active_label().map(str::to_owned)
    });
    assert_eq!(shown.as_deref(), Some("Imported comparison"));
}

#[gpui::test]
fn asks_about_unsaved_changes_before_an_import_to_a_new_build(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_mode_guard") else {
        return;
    };
    let (app, session, tab, cx) = open_import(&fixture, cx);
    session.update(cx, |session, cx| {
        session.set_build_header(Some(30), None, cx);
    });
    cx.run_until_parked();

    enter_code(&tab, OTHER_XML, cx);
    press_enter(&tab, cx);
    assert!(app.read_with(cx, |app, _| app.is_unsaved_prompt_open()));
    app.update(cx, DesktopApp::cancel_pending_guard);
    cx.run_until_parked();
    assert_eq!(
        session.read_with(cx, |session, _| session.build().map(|b| b.level)),
        Some(30)
    );

    press_enter(&tab, cx);
    app.update_in(cx, DesktopApp::discard_pending_guard);
    cx.run_until_parked();
    assert_eq!(
        session.read_with(cx, |session, _| session.build().map(|b| b.level)),
        Some(42)
    );
    assert!(notice(cx).starts_with("Imported PoE 1"));
}

#[gpui::test]
fn saving_in_the_guard_persists_the_original_then_imports_the_new_build(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_save_guard") else {
        return;
    };
    let (app, session, tab, cx) = open_import(&fixture, cx);
    assert!(
        session
            .read_with(cx, |session, _| session.build_session().save_build("Main"))
            .is_ok()
    );
    session.update(cx, |session, cx| {
        session.set_build_header(Some(30), None, cx);
    });
    cx.run_until_parked();
    tab.update(cx, |tab, cx| tab.choose_mode(ImportMode::New, cx));
    enter_code(&tab, OTHER_XML, cx);
    press_enter(&tab, cx);
    assert!(app.read_with(cx, |app, _| app.is_unsaved_prompt_open()));

    app.update_in(cx, DesktopApp::save_and_complete_guard);
    cx.run_until_parked();
    assert!(!app.read_with(cx, |app, _| app.is_unsaved_prompt_open()));
    assert_eq!(
        session.read_with(cx, |session, _| session.build().map(|build| build.level)),
        Some(42)
    );
    let saved_level = session.read_with(cx, |session, _| {
        session
            .build_session()
            .load_saved_build("Main", pob_build::OldVersion::Convert)
            .map(|build| build.level)
    });
    assert_eq!(saved_level.ok(), Some(30));
}

#[gpui::test]
fn a_build_of_the_other_game_is_always_a_new_build(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_mode_other_game") else {
        return;
    };
    let (_, session, tab, cx) = open_import(&fixture, cx);
    enter_code(&tab, OTHER_XML, cx);
    assert!(cx.debug_bounds("import-modes").is_some());
    tab.update(cx, |tab, cx| tab.choose_mode(ImportMode::Compare, cx));

    enter_code(&tab, POE2_XML, cx);
    assert_eq!(tab.read_with(cx, ImportPanel::mode), ImportMode::New);
    assert!(cx.debug_bounds("import-modes").is_none());
    press_enter(&tab, cx);
    let game = session.read_with(cx, |session, _| session.active_game());
    assert_eq!(game, Game::Poe2);
}

/// The Builds page stays open with the reason when the text is no build.
#[gpui::test]
fn the_panel_shows_why_it_cannot_read_a_build(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_mode_failed") else {
        return;
    };
    let (app, _, tab, cx) = open_import(&fixture, cx);
    enter_code(&tab, "<Items/>", cx);
    assert!(tab.read_with(cx, |tab, _| tab.error().is_some()));
    assert!(!tab.read_with(cx, ImportPanel::can_submit));
    press_enter(&tab, cx);
    assert!(app.read_with(cx, |app, _| app.is_builds_home_open()));

    enter_code(&tab, OTHER_XML, cx);
    assert!(tab.read_with(cx, |tab, _| tab.error().is_none()));
    assert!(tab.read_with(cx, ImportPanel::can_submit));
}
