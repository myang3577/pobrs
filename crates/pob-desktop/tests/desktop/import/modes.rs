//! Import modes: a new build, the active build after a warning, and a comparison.

use gpui::TestAppContext;
use pob_desktop::tabs::import::mode::ImportMode;

use super::{OTHER_XML, enter_code, notice, open_import, press_enter};
use crate::support::app::new_fixture;
use pob_desktop::tabs::import::ImportTab;
use pob_desktop::{DesktopApp, SessionController, TabId};

#[gpui::test]
fn imports_to_a_new_build_while_the_build_has_no_saved_file(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_mode_new") else {
        return;
    };
    let (_, _, tab, cx) = open_import(&fixture, cx);
    let (mode, selected) = tab.read_with(cx, |tab, cx| {
        (
            tab.mode(cx),
            tab.mode_select()
                .read(cx)
                .selected_label()
                .map(str::to_owned),
        )
    });
    assert_eq!(mode, ImportMode::New);
    assert_eq!(selected.as_deref(), Some("Import to a new build"));
}

#[gpui::test]
fn asks_before_an_import_replaces_the_saved_build(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_mode_active") else {
        return;
    };
    let (_, session, tab, cx) = open_import(&fixture, cx);
    let saved = session.read_with(cx, |session, _| session.build_session().save_build("Main"));
    assert!(saved.is_ok());
    session.update(cx, SessionController::refresh);
    cx.run_until_parked();
    assert_eq!(tab.read_with(cx, ImportTab::mode), ImportMode::Active);

    enter_code(&tab, OTHER_XML, cx);
    press_enter(&tab, cx);
    assert!(tab.read_with(cx, |tab, _| tab.is_confirming()));
    tab.update(cx, |tab, cx| tab.answer_import(false, cx));
    cx.run_until_parked();
    let level = session.read_with(cx, |session, _| session.build().map(|b| b.level));
    assert_eq!(level, Some(1), "Cancel keeps the build");

    press_enter(&tab, cx);
    tab.update(cx, |tab, cx| tab.answer_import(true, cx));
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
    tab.update(cx, |tab, cx| tab.choose_mode(ImportMode::Comparison, cx));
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
        "upstream opens the Compare tab after an import as comparison"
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
        session.set_build_header(Some(30), "Marauder".to_owned(), None, None, cx);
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
        session.set_build_header(Some(30), "Marauder".to_owned(), None, None, cx);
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
