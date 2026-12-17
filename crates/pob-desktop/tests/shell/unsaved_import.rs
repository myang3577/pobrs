//! An imported build without a saved name exists nowhere else, so the guards that replace or close
//! the build ask first, as they do for unsaved changes.

use gpui::{Entity, TestAppContext, VisualTestContext};
use pob_app::ImportTarget;
use pob_core::Game;
use pob_desktop::{DesktopApp, WorkbenchStore};
use pob_fixtures::DesktopFixture;

use super::{open_shell, write_both_games};

const IMPORTED_XML: &str = r#"<PathOfBuilding><Build level="90" className="Marauder"/><Tree activeSpec="1"><Spec classId="1" nodes=""/></Tree></PathOfBuilding>"#;

fn import(store: &Entity<WorkbenchStore>, visual: &mut VisualTestContext) {
    store.update(visual, |store, cx| {
        store.import_build(IMPORTED_XML.to_owned(), ImportTarget::New, None, cx);
    });
    visual.run_until_parked();
}

/// Whether `request` opens the unsaved-changes question. Cancels it.
fn asks(
    app: &Entity<DesktopApp>,
    visual: &mut VisualTestContext,
    request: impl FnOnce(&mut DesktopApp, &mut gpui::Window, &mut gpui::Context<DesktopApp>),
) -> bool {
    app.update_in(visual, request);
    visual.run_until_parked();
    let asked = app.read_with(visual, |app, _| app.is_unsaved_prompt_open());
    app.update(visual, DesktopApp::cancel_pending_guard);
    visual.run_until_parked();
    asked
}

#[gpui::test]
fn an_unsaved_import_asks_before_a_game_switch_a_new_build_or_a_close(cx: &mut TestAppContext) {
    let Ok(fixture) = DesktopFixture::new("unsaved_import_guard") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, store, visual) = open_shell(&fixture, data_dir, cx);
    import(&store, visual);
    assert!(!store.read_with(visual, |s, _| s.is_dirty()));
    assert!(store.read_with(visual, |s, _| s.has_unsaved_work()));

    assert!(asks(&app, visual, |app, _, cx| {
        app.request_switch_game(Game::Poe2, cx);
    }));
    assert!(asks(&app, visual, |app, _, cx| app.request_new_build(cx)));
    assert!(asks(&app, visual, DesktopApp::request_close_build));
    assert!(!visual.simulate_close(), "the window close asks");
    visual.run_until_parked();
    app.update(visual, DesktopApp::cancel_pending_guard);
    visual.run_until_parked();
    assert_eq!(store.read_with(visual, |s, _| s.active_game()), Game::Poe1);
    let level = store.read_with(visual, |s, _| s.build().map(|b| b.level));
    assert_eq!(level, Some(90), "the imported build stays");
}

#[gpui::test]
fn a_saved_import_and_a_new_build_replace_without_a_question(cx: &mut TestAppContext) {
    let Ok(fixture) = DesktopFixture::new("saved_import_guard") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, store, visual) = open_shell(&fixture, data_dir, cx);
    import(&store, visual);
    store.update(visual, |s, cx| {
        s.save_build("Imported".to_owned(), |_, _| {}, cx);
    });
    visual.run_until_parked();
    assert!(!store.read_with(visual, |s, _| s.has_unsaved_work()));

    assert!(!asks(&app, visual, |app, _, cx| app.request_new_build(cx)));
    assert!(
        !store.read_with(visual, |s, _| s.has_unsaved_work()),
        "a new build is no import"
    );
    assert!(!asks(&app, visual, |app, _, cx| {
        app.request_switch_game(Game::Poe2, cx);
    }));
    assert_eq!(store.read_with(visual, |s, _| s.active_game()), Game::Poe2);
}
