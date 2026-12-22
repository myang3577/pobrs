//! A build for an older game version asks to convert it before it opens, as upstream
//! `buildMode:OpenConversionPopup` does, from the Import tab and from the Builds home page.

use gpui::{Entity, TestAppContext, VisualTestContext};
use pob_build::ImportTarget;
use pob_desktop::home::builds::BuildsHome;
use pob_desktop::home::document_home::DocumentHome;
use pob_desktop::widgets::document_list::{EntryId, EntryKind};
use pob_desktop::{DesktopApp, SessionController};

use super::{expect_builds_home, open_builds_home};
use crate::shell::{click, open_dirty_shell, open_shell, write_both_games};
use crate::support::app::new_fixture;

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

/// Saves [`OLD_XML`] as the build `Old` and returns its row in the Builds home list.
fn save_old(session: &Entity<SessionController>, visual: &VisualTestContext) -> EntryId {
    let builds_dir = session.read_with(visual, |session, _| {
        session.build_session().library().builds_dir()
    });
    assert!(std::fs::create_dir_all(&builds_dir).is_ok());
    assert!(std::fs::write(builds_dir.join("Old.xml"), OLD_XML).is_ok());
    EntryId {
        kind: EntryKind::Document,
        path: "Old".to_owned(),
    }
}

/// Saves [`OLD_XML`] and opens it from the Builds home page. Returns its row.
fn open_saved_old(
    app: &Entity<DesktopApp>,
    session: &Entity<SessionController>,
    visual: &mut VisualTestContext,
) -> Option<EntryId> {
    let row = save_old(session, visual);
    let home = open_builds_home(app, visual)?;
    home.update(visual, |home, cx| home.open_row(row.clone(), cx));
    visual.run_until_parked();
    Some(row)
}

/// Clicks Cancel in the prompt and returns the error banner of the Builds home list that
/// shows again.
fn cancel_to_list(
    app: &Entity<DesktopApp>,
    visual: &mut VisualTestContext,
) -> Option<(Entity<BuildsHome>, String)> {
    click(visual, "game-version-cancel");
    assert!(
        app.read_with(visual, |app, _| app.is_builds_home_open()),
        "Cancel goes back to the list"
    );
    let home = expect_builds_home(app, visual)?;
    let banner = home.read_with(visual, |home, _| {
        home.banner()
            .filter(|banner| banner.is_error)
            .map(|banner| banner.message.clone())
    });
    banner.map(|message| (home, message))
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
    assert!(app.read_with(visual, DesktopApp::has_open_modal));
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
fn an_old_saved_build_waits_in_builds_home_until_it_is_converted(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("game_version_saved") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);
    let Some(row) = open_saved_old(&app, &session, visual) else {
        return;
    };
    assert!(prompt(&session, visual).is_some());
    let cancelled = cancel_to_list(&app, visual);
    assert!(
        cancelled
            .as_ref()
            .is_some_and(|(_, message)| message.contains("wasn't converted"))
    );
    let Some((home, _)) = cancelled else {
        return;
    };

    home.update(visual, |home, cx| home.open_row(row, cx));
    visual.run_until_parked();
    click(visual, "game-version-convert");
    assert!(!app.read_with(visual, |app, _| app.is_builds_home_open()));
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

#[gpui::test]
fn cancel_after_the_unsaved_prompt_reopens_builds_home_with_the_banner(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("game_version_saved_guard") else {
        return;
    };
    let (app, session, visual) = open_dirty_shell(&fixture, cx);
    if open_saved_old(&app, &session, visual).is_none() {
        return;
    }
    assert!(app.read_with(visual, |app, _| app.is_unsaved_prompt_open()));
    assert!(!app.read_with(visual, |app, _| app.is_builds_home_open()));
    app.update_in(visual, |app, window, cx| {
        app.discard_pending_guard(window, cx);
    });
    visual.run_until_parked();
    assert!(prompt(&session, visual).is_some());

    let cancelled = cancel_to_list(&app, visual);
    assert!(cancelled.is_some_and(|(_, message)| message.contains("wasn't converted")));
    assert_eq!(level(&session, visual), Some(42), "the active build stays");
}
