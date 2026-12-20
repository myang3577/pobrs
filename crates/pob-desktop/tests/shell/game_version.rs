//! A build for an older game version asks to convert it before it opens, as upstream
//! `buildMode:OpenConversionPopup` does, from the Import tab and from `Saved builds`.

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
use pob_build::{ImportTarget, SavedKind};
use pob_desktop::SessionController;
use pob_desktop::dialogs::builds::rules::SelectedRow;

use super::builds::open_builds_modal;
use super::{open_shell, write_both_games};
use crate::support::new_fixture;

/// A `PoE` 1 build made before 3.0. Its spec is on the tree of the test data.
const OLD_XML: &str = r#"<PathOfBuilding><Build targetVersion="2_6" level="7" className="Marauder"/><Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes=""/></Tree></PathOfBuilding>"#;

fn level(session: &Entity<SessionController>, visual: &VisualTestContext) -> Option<u32> {
    session.read_with(visual, |session, _| {
        session.build().map(|build| build.level)
    })
}

fn prompt(session: &Entity<SessionController>, visual: &VisualTestContext) -> Option<String> {
    session.read_with(visual, |session, _| {
        session.conversion_prompt().map(str::to_owned)
    })
}

/// Clicks the button `selector` of the prompt.
fn click(visual: &mut VisualTestContext, selector: &'static str) {
    let _ = visual.refresh();
    let bounds = visual.debug_bounds(selector);
    assert!(bounds.is_some(), "{selector} shows");
    if let Some(bounds) = bounds {
        visual.simulate_click(bounds.center(), Modifiers::default());
    }
    visual.run_until_parked();
}

fn import_old(session: &Entity<SessionController>, visual: &mut VisualTestContext) {
    session.update(visual, |session, cx| {
        session.import_build(OLD_XML.to_owned(), ImportTarget::New, None, cx);
    });
    visual.run_until_parked();
}

#[gpui::test]
fn an_old_import_opens_only_after_convert(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("game_version_import") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);
    let before = level(&session, visual);
    assert_ne!(before, Some(7));

    import_old(&session, visual);
    assert_eq!(prompt(&session, visual).as_deref(), Some("3.30"));
    assert!(app.read_with(visual, pob_desktop::DesktopApp::has_open_modal));
    assert_eq!(
        level(&session, visual),
        before,
        "the build waits for the answer"
    );
    click(visual, "game-version-cancel");
    assert_eq!(prompt(&session, visual), None);
    assert_eq!(
        level(&session, visual),
        before,
        "Cancel keeps the active build"
    );
    assert_eq!(
        session.read_with(visual, |session, _| session.error().map(str::to_owned)),
        None
    );

    import_old(&session, visual);
    click(visual, "game-version-convert");
    assert_eq!(prompt(&session, visual), None);
    assert_eq!(level(&session, visual), Some(7));
    let path = fixture.root().join("converted.xml");
    let exported = session.read_with(visual, |session, _| {
        session.build_session().export_build_file(&path)
    });
    assert!(exported.is_ok());
    assert!(
        std::fs::read_to_string(&path).is_ok_and(|xml| xml.contains(r#"targetVersion="3_0""#)),
        "the build has the live game version"
    );
    assert!(
        !session.read_with(visual, |session, _| session.is_dirty()),
        "upstream converts on load, so nothing is unsaved"
    );
}

#[gpui::test]
fn an_old_saved_build_waits_in_saved_builds_until_it_is_converted(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("game_version_saved") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);
    let builds_dir = session.read_with(visual, |session, _| {
        session.build_session().library().builds_dir()
    });
    assert!(std::fs::create_dir_all(&builds_dir).is_ok());
    assert!(std::fs::write(builds_dir.join("Old.xml"), OLD_XML).is_ok());
    let row = || SelectedRow {
        kind: SavedKind::Build,
        path: "Old".to_owned(),
    };

    let Some(modal) = open_builds_modal(&app, visual) else {
        return;
    };
    modal.update(visual, |modal, cx| modal.open_row(row(), cx));
    visual.run_until_parked();
    assert!(prompt(&session, visual).is_some());
    click(visual, "game-version-cancel");
    assert!(
        app.read_with(visual, |app, _| app.is_builds_open()),
        "Cancel goes back to the list"
    );
    let banner = modal.read_with(visual, |modal, _| {
        modal
            .banner()
            .map(|banner| (banner.is_error, banner.message.clone()))
    });
    assert!(
        banner.is_some_and(|(is_error, message)| is_error && message.contains("not converted"))
    );

    modal.update(visual, |modal, cx| modal.open_row(row(), cx));
    visual.run_until_parked();
    click(visual, "game-version-convert");
    assert!(!app.read_with(visual, |app, _| app.is_builds_open()));
    assert_eq!(level(&session, visual), Some(7));
    assert_eq!(
        session.read_with(visual, |session, _| {
            session
                .build()
                .and_then(|build| build.session.active_build_name.clone())
        }),
        Some("Old".to_owned())
    );
}
