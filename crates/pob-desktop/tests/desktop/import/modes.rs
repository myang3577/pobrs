//! Import modes: a new build, the active build after a warning, and a comparison.

use gpui::{Entity, TestAppContext, VisualTestContext};
use pob_core::Game;
use pob_desktop::home::builds::import::mode::ImportMode;

use super::{OTHER_XML, POE2_XML, enter_code, notice, open_import, press_enter};
use crate::support::app::new_fixture;
use pob_desktop::home::builds::import::ImportPanel;
use pob_desktop::{DesktopApp, SessionController, TabId};

#[gpui::test]
fn a_build_without_a_saved_file_cannot_be_replaced(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_mode_new") else {
        return;
    };
    let (_, _, panel, cx) = open_import(&fixture, cx);
    panel.update(cx, |panel, cx| panel.choose_mode(ImportMode::Replace, cx));
    assert_eq!(panel.read_with(cx, ImportPanel::mode), ImportMode::New);
}

/// Saves the open build as "Main" and chooses to replace it.
fn choose_replace(
    session: &Entity<SessionController>,
    tab: &Entity<ImportPanel>,
    cx: &mut VisualTestContext,
) {
    let saved = session.read_with(cx, |session, _| session.build_session().save_build("Main"));
    assert!(saved.is_ok());
    session.update(cx, SessionController::refresh);
    cx.run_until_parked();
    assert_eq!(tab.read_with(cx, ImportPanel::mode), ImportMode::New);
    tab.update(cx, |tab, cx| tab.choose_mode(ImportMode::Replace, cx));
}

/// A build of the other game cannot replace the open build, so it opens without the question.
#[gpui::test]
fn a_build_of_the_other_game_replaces_nothing(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_mode_other_game") else {
        return;
    };
    let (_, session, tab, cx) = open_import(&fixture, cx);
    choose_replace(&session, &tab, cx);
    enter_code(&tab, POE2_XML, cx);
    press_enter(&tab, cx);
    assert!(!tab.read_with(cx, |tab, _| tab.is_confirming()));
    let (game, kept) = session.read_with(cx, |session, _| {
        (session.active_game(), session.kept_build())
    });
    assert_eq!(game, Game::Poe2);
    assert_eq!(kept.and_then(|kept| kept.name).as_deref(), Some("Main"));
}

#[gpui::test]
fn asks_before_an_import_replaces_the_saved_build(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_mode_active") else {
        return;
    };
    let (_, session, tab, cx) = open_import(&fixture, cx);
    choose_replace(&session, &tab, cx);

    enter_code(&tab, OTHER_XML, cx);
    press_enter(&tab, cx);
    assert!(tab.read_with(cx, |tab, _| tab.is_confirming()));
    tab.update(cx, |tab, cx| tab.answer_replace(false, cx));
    cx.run_until_parked();
    let level = session.read_with(cx, |session, _| session.build().map(|b| b.level));
    assert_eq!(level, Some(1), "Cancel keeps the build");

    press_enter(&tab, cx);
    tab.update(cx, |tab, cx| tab.answer_replace(true, cx));
    cx.run_until_parked();
    let (level, name, dirty) = session.read_with(cx, |session, _| {
        let build = session.build();
        (
            build.map(|b| b.level),
            build.and_then(|b| b.session.active_build_name.clone()),
            session.is_dirty(),
        )
    });
    assert_eq!(level, Some(42));
    assert_eq!(name.as_deref(), Some("Main"), "the build keeps its file");
    assert!(dirty);
}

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

    let labels = session.read_with(cx, |session, _| {
        session.build_session().compare_view().map(|v| v.labels)
    });
    assert_eq!(labels.ok(), Some(vec!["Imported comparison".to_owned()]));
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
    assert!(notice(&session, cx).starts_with("Imported PoE 1"));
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

/// The Builds page stays open when an import or a comparison fails, so it shows the error.
#[gpui::test]
fn the_builds_page_shows_why_an_import_failed(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_mode_failed") else {
        return;
    };
    let (app, session, tab, cx) = open_import(&fixture, cx);
    for (mode, text) in [
        (ImportMode::New, "<Items/>"),
        (ImportMode::Compare, POE2_XML),
    ] {
        session.update(cx, SessionController::clear_error);
        cx.run_until_parked();
        assert!(cx.debug_bounds("dismiss-error").is_none());

        tab.update(cx, |tab, cx| tab.choose_mode(mode, cx));
        enter_code(&tab, text, cx);
        press_enter(&tab, cx);
        let _ = cx.refresh();
        assert!(app.read_with(cx, |app, _| app.is_builds_home_open()));
        assert!(cx.debug_bounds("dismiss-error").is_some(), "{mode:?}");
    }
}
