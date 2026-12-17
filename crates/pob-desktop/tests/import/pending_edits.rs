//! Shell actions that run while notes edits are queued.

use gpui::{Entity, EntityInputHandler, TestAppContext, VisualTestContext};
use pob_core::codec::decode_share_code;
use pob_desktop::tabs::import::ImportTab;
use pob_desktop::{DesktopApp, WorkbenchStore};
use pob_fixtures::DesktopFixture;

use super::open_import;

fn queue_notes(
    app: &Entity<DesktopApp>,
    store: &Entity<WorkbenchStore>,
    cx: &mut VisualTestContext,
) {
    let area = app.read_with(cx, |app, cx| app.notes_tab().read(cx).area().clone());
    store.update(cx, WorkbenchStore::refresh);
    area.update_in(cx, |area, window, cx| {
        area.replace_text_in_range(None, "Queued notes", window, cx);
    });
    assert!(store.read_with(cx, |store, _| store.has_pending_edits()));
}

#[gpui::test]
fn close_and_quit_ask_when_a_clean_build_has_queued_notes(cx: &mut TestAppContext) {
    let Ok(fixture) = DesktopFixture::new("notes_pending_close") else {
        return;
    };
    let (app, store, _, cx) = open_import(&fixture, cx);
    assert!(
        store
            .read_with(cx, |store, _| store.workbench().save_build("Main"))
            .is_ok()
    );
    store.update(cx, WorkbenchStore::refresh);
    cx.run_until_parked();

    queue_notes(&app, &store, cx);
    assert!(!store.read_with(cx, |store, _| store.workbench().is_dirty()));
    assert!(!cx.simulate_close());
    assert!(app.read_with(cx, |app, _| app.is_unsaved_prompt_open()));
    app.update(cx, DesktopApp::cancel_pending_guard);

    app.update(cx, DesktopApp::request_quit);
    assert!(app.read_with(cx, |app, _| app.is_unsaved_prompt_open()));
    app.update(cx, DesktopApp::cancel_pending_guard);
    cx.run_until_parked();
    let notes = store.read_with(cx, |store, _| {
        store.build().map(|build| build.notes.clone())
    });
    assert_eq!(notes.as_deref(), Some("Queued notes"));
}

#[gpui::test]
fn generate_includes_notes_queued_before_it(cx: &mut TestAppContext) {
    let Ok(fixture) = DesktopFixture::new("export_pending_notes") else {
        return;
    };
    let (app, store, tab, cx) = open_import(&fixture, cx);
    queue_notes(&app, &store, cx);
    tab.update(cx, ImportTab::generate);
    cx.run_until_parked();

    let code = tab.read_with(cx, ImportTab::share_code);
    let xml = code
        .as_deref()
        .and_then(|code| decode_share_code(code).ok());
    assert!(xml.is_some_and(|xml| xml.contains("<Notes>Queued notes</Notes>")));
}

#[gpui::test]
fn an_edit_queued_after_generate_invalidates_its_code(cx: &mut TestAppContext) {
    let Ok(fixture) = DesktopFixture::new("export_stale_revision") else {
        return;
    };
    let (app, store, tab, cx) = open_import(&fixture, cx);
    tab.update(cx, ImportTab::generate);
    queue_notes(&app, &store, cx);
    cx.run_until_parked();
    assert_eq!(tab.read_with(cx, ImportTab::share_code), None);
}
