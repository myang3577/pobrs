//! GPUI interaction tests for [`BuildsHome`], [`SaveAsModal`], XML file prompts, unnamed build
//! quick-save (`Ctrl/Cmd+S`), guarded unnamed-build saving, right-column Import box, and
//! home navigation (`Back`, `Escape`, and tab-shortcut isolation).

mod game_version;
mod keys;
mod menus;
mod reopen;
mod similar;
mod user_folder;

use gpui::{ClipboardItem, Entity, Modifiers, TestAppContext, VisualTestContext};
use pob_desktop::actions::Save;
use pob_desktop::dialogs::save_as::SaveAsModal;
use pob_desktop::home::builds::BuildsHome;
use pob_desktop::home::document_home::DocumentHome;
use pob_desktop::widgets::document_list::{EntryId, EntryKind};
use pob_desktop::{DesktopApp, SessionController, TabId};

use super::{click, open_shell, write_both_games};
use crate::support::app::new_fixture;

fn active_build_name(
    session: &Entity<SessionController>,
    visual: &VisualTestContext,
) -> Option<String> {
    session.read_with(visual, |s, _| {
        s.build().and_then(|b| b.session.active_build_name.clone())
    })
}

/// Creates saved-build `folders`, then saves the active build as each of `builds`.
pub(crate) fn save_library(
    session: &Entity<SessionController>,
    visual: &mut VisualTestContext,
    folders: &[&str],
    builds: &[&str],
) {
    session.update(visual, |s, cx| {
        for folder in folders {
            s.create_saved_folder((*folder).to_owned(), |_, _| {}, cx);
        }
        for build in builds {
            s.save_build((*build).to_owned(), |_, _| {}, cx);
        }
    });
}

pub(crate) fn expect_builds_home(
    app: &Entity<DesktopApp>,
    visual: &mut VisualTestContext,
) -> Option<Entity<BuildsHome>> {
    visual.run_until_parked();
    assert!(app.read_with(visual, |a, _| a.is_builds_home_open()));
    let home = app.read_with(visual, |a, _| a.builds_home());
    assert!(home.is_some(), "the Builds home page opens");
    home
}

/// The paths of the rows that the list shows.
pub(crate) fn visible_paths(home: &Entity<BuildsHome>, visual: &VisualTestContext) -> Vec<String> {
    home.read_with(visual, |h, _| {
        h.visible_rows().into_iter().map(|row| row.path).collect()
    })
}

/// `key` with the secondary modifier of the platform: Cmd on macOS, Ctrl elsewhere.
pub(crate) fn secondary_key(key: &str) -> String {
    if cfg!(target_os = "macos") {
        format!("cmd-{key}")
    } else {
        format!("ctrl-{key}")
    }
}

/// Opens a shell and the home with the build `Pinnacle` cut and the folder `Acts` open.
pub(crate) fn shell_with_cut_pinnacle_in_acts<'a>(
    fixture_name: &str,
    cx: &'a mut TestAppContext,
) -> Option<(
    Entity<DesktopApp>,
    &'a mut VisualTestContext,
    Entity<BuildsHome>,
)> {
    let fixture = new_fixture(fixture_name)?;
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);
    save_library(&session, visual, &["Acts"], &["Pinnacle"]);
    visual.run_until_parked();
    let home = open_builds_home(&app, visual)?;
    let pinnacle = EntryId {
        kind: EntryKind::Document,
        path: "Pinnacle".to_owned(),
    };
    let acts = EntryId {
        kind: EntryKind::Folder,
        path: "Acts".to_owned(),
    };
    home.update(visual, |h, cx| {
        h.set_clipboard(true, pinnacle, cx);
        h.open_row(acts, cx);
    });
    visual.run_until_parked();
    Some((app, visual, home))
}

pub(crate) fn open_builds_home(
    app: &Entity<DesktopApp>,
    visual: &mut VisualTestContext,
) -> Option<Entity<BuildsHome>> {
    app.update_in(visual, |a, window, cx| {
        a.open_builds_home(None, window, cx);
    });
    expect_builds_home(app, visual)
}

#[gpui::test]
fn builds_home_folders_search_and_active_rename_work(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("builds_folders_flow") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);

    // Save action on an unnamed build opens Save As (titled "Save") to name it.
    visual.dispatch_action(Save);
    visual.run_until_parked();
    assert!(app.read_with(visual, |a, _| a.is_save_as_open()));
    assert!(!app.read_with(visual, |a, _| a.is_builds_home_open()));
    let Some(save_modal) = app.read_with(visual, |a, _| a.save_as_modal()) else {
        return;
    };
    save_modal.update(visual, |m, cx| {
        m.open_new_folder(cx);
        m.set_new_folder_name("Boss", cx);
        m.submit_new_folder(cx);
    });
    visual.run_until_parked();
    save_modal.update(visual, |m, cx| {
        m.set_name("Uber", cx);
        m.submit_save(cx);
    });
    visual.run_until_parked();
    assert!(!app.read_with(visual, |a, _| a.is_save_as_open()));
    assert_eq!(
        active_build_name(&session, visual).as_deref(),
        Some("Boss/Uber")
    );

    // Open Builds home: starts in the active build's folder ("Boss").
    let Some(home) = open_builds_home(&app, visual) else {
        return;
    };
    assert_eq!(
        home.read_with(visual, |h, _| h.open_folder().to_owned()),
        "Boss"
    );

    // Create subfolder "Sub", open it (empty), then return to root via breadcrumb.
    home.update_in(visual, |h, window, cx| {
        h.open_new_folder(window, cx);
        assert_eq!(h.pending_label().as_deref(), Some("New Folder"));
        h.set_pending_name("  Sub  ", cx);
        h.submit_pending(window, cx);
    });
    visual.run_until_parked();
    home.update(visual, |h, cx| {
        h.open_row(
            EntryId {
                kind: EntryKind::Folder,
                path: "Boss/Sub".to_owned(),
            },
            cx,
        );
    });
    visual.run_until_parked();
    assert_eq!(
        home.read_with(visual, |h, _| h.open_folder().to_owned()),
        "Boss/Sub"
    );
    assert!(home.read_with(visual, |h, _| h.visible_rows().is_empty()));

    // Navigate to root -> Boss/Uber hidden until recursive search finds it.
    home.update(visual, |h, cx| h.navigate_breadcrumb(String::new(), cx));
    home.update(visual, |h, cx| h.set_search("uber", cx));
    let found = visible_paths(&home, visual);
    assert_eq!(found, vec!["Boss/Uber"]);

    // Rename active build; active_build_name follows and remains clean.
    home.update_in(visual, |h, window, cx| {
        h.start_row_action(
            EntryId {
                kind: EntryKind::Document,
                path: "Boss/Uber".to_owned(),
            },
            "rename",
            window,
            cx,
        );
        assert_eq!(h.pending_label().as_deref(), Some("Rename Build"));
        h.set_pending_name("Pinnacle", cx);
        h.submit_pending(window, cx);
    });
    visual.run_until_parked();
    assert_eq!(
        active_build_name(&session, visual).as_deref(),
        Some("Boss/Pinnacle")
    );
    assert!(!session.read_with(visual, |s, _| s.is_dirty()));
}

#[gpui::test]
fn builds_home_back_escape_and_import_box_work(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("builds_home_nav_import") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);

    // Open Builds home and return via Back button.
    let Some(_) = open_builds_home(&app, visual) else {
        return;
    };
    assert!(!app.read_with(visual, DesktopApp::has_open_modal));
    click(visual, "builds-home-back");
    assert!(!app.read_with(visual, |a, _| a.is_builds_home_open()));

    // Open Builds home, start New Folder: first Escape cancels the form, second closes home.
    let Some(home) = open_builds_home(&app, visual) else {
        return;
    };
    home.update_in(visual, BuildsHome::open_new_folder);
    visual.run_until_parked();
    assert_eq!(
        home.read_with(visual, |h, _| h.pending_label()),
        Some("New Folder".to_owned())
    );
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(app.read_with(visual, |a, _| a.is_builds_home_open()));
    assert!(home.read_with(visual, |h, _| h.pending_label().is_none()));
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(!app.read_with(visual, |a, _| a.is_builds_home_open()));

    // Right-column Import box imports valid XML as a new build and leaves the home page.
    let Some(home) = open_builds_home(&app, visual) else {
        return;
    };
    let import_xml = r#"<PathOfBuilding><Build targetVersion="3_0" level="83" className="Marauder"/><Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes=""/></Tree></PathOfBuilding>"#;
    let import_box = home.read_with(visual, |h, _| h.import_box().clone());
    import_box.update(visual, |box_, cx| box_.set_text(import_xml, cx));
    visual.run_until_parked();
    assert!(import_box.read_with(visual, |box_, _| box_.can_import()));
    home.update(visual, BuildsHome::submit_import);
    visual.run_until_parked();
    assert!(!app.read_with(visual, |a, _| a.is_builds_home_open()));
    assert_eq!(
        session.read_with(visual, |s, _| s.build().map(|b| b.level)),
        Some(83)
    );
    assert_eq!(
        app.read_with(visual, |a, _| a.active_tab()),
        Some(TabId::Tree)
    );

    // Importing again while the imported build is still unsaved asks before replacing it.
    let Some(home) = open_builds_home(&app, visual) else {
        return;
    };
    let import_box = home.read_with(visual, |h, _| h.import_box().clone());
    import_box.update(visual, |box_, cx| box_.set_text(import_xml, cx));
    visual.run_until_parked();
    home.update(visual, BuildsHome::submit_import);
    visual.run_until_parked();
    assert!(!app.read_with(visual, |a, _| a.is_builds_home_open()));
    assert!(app.read_with(visual, |a, _| a.is_unsaved_prompt_open()));
}

#[gpui::test]
fn builds_home_clipboard_and_folder_delete_rules_work(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("builds_clip_delete") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);

    save_library(&session, visual, &["Boss", "EmptyDir"], &["Boss/Pinnacle"]);
    visual.run_until_parked();

    let Some(home) = open_builds_home(&app, visual) else {
        return;
    };

    // Cutting folder Boss and pasting inside Boss reports an error banner.
    home.update_in(visual, |h, window, cx| {
        h.navigate_breadcrumb(String::new(), cx);
        h.set_clipboard(
            true,
            EntryId {
                kind: EntryKind::Folder,
                path: "Boss".to_owned(),
            },
            cx,
        );
        h.open_row(
            EntryId {
                kind: EntryKind::Folder,
                path: "Boss".to_owned(),
            },
            cx,
        );
        h.paste_clipboard(window, cx);
    });
    visual.run_until_parked();
    assert_eq!(
        home.read_with(visual, |h, _| h.banner().map(|b| b.message.clone())),
        Some("A folder cannot be moved into itself.".to_owned())
    );

    // Empty folder deletes immediately; non-empty folder opens Confirm Folder Delete.
    home.update_in(visual, |h, window, cx| {
        h.navigate_breadcrumb(String::new(), cx);
        h.start_row_action(
            EntryId {
                kind: EntryKind::Folder,
                path: "EmptyDir".to_owned(),
            },
            "delete",
            window,
            cx,
        );
    });
    visual.run_until_parked();
    assert!(home.read_with(visual, |h, _| h.pending_label().is_none()));

    home.update_in(visual, |h, window, cx| {
        h.start_row_action(
            EntryId {
                kind: EntryKind::Folder,
                path: "Boss".to_owned(),
            },
            "delete",
            window,
            cx,
        );
    });
    assert_eq!(
        home.read_with(visual, |h, _| h.pending_label()),
        Some("Confirm Folder Delete".to_owned())
    );
    home.update_in(visual, BuildsHome::submit_pending);
    visual.run_until_parked();
    assert_eq!(active_build_name(&session, visual), None);
    assert!(session.read_with(visual, |s, _| s.is_dirty()));
}

#[gpui::test]
fn paste_in_builds_search_types_text_and_keeps_the_cut_build(cx: &mut TestAppContext) {
    let Some((_, visual, home)) = shell_with_cut_pinnacle_in_acts("builds_search_paste", cx) else {
        return;
    };

    let bounds = visual.debug_bounds("builds-search");
    assert!(
        bounds.is_some(),
        "the search field should have painted bounds"
    );
    let Some(search) = bounds else {
        return;
    };
    visual.simulate_click(search.center(), Modifiers::default());
    visual.write_to_clipboard(ClipboardItem::new_string("Pinnacle".to_owned()));
    visual.simulate_keystrokes(&secondary_key("v"));
    visual.run_until_parked();

    // The text field takes the paste, so the cut build stays in the root folder, and the search
    // hides the folder.
    home.update(visual, |h, cx| h.navigate_breadcrumb(String::new(), cx));
    let paths = visible_paths(&home, visual);
    assert_eq!(paths, vec!["Pinnacle".to_owned()]);
}

#[gpui::test]
fn save_as_modal_validates_duplicates_and_creates_folders(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("save_as_flow") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);

    session.update(visual, |s, cx| {
        s.save_build("Starter".to_owned(), |_, _| {}, cx);
    });
    visual.run_until_parked();

    app.update_in(visual, DesktopApp::open_save_as_dialog);
    visual.run_until_parked();
    let modal = app.read_with(visual, |a, _| a.save_as_modal());
    assert!(modal.is_some(), "the Save As dialog opens");
    let Some(modal) = modal else {
        return;
    };

    assert!(modal.read_with(visual, |m, _| m.is_loaded()));
    assert_eq!(modal.read_with(visual, SaveAsModal::name), "Starter");
    assert!(modal.read_with(visual, SaveAsModal::is_duplicate));
    assert!(!modal.read_with(visual, SaveAsModal::can_submit));

    modal.update(visual, |m, cx| {
        m.open_new_folder(cx);
        m.set_new_folder_name("Bossers", cx);
        m.submit_new_folder(cx);
    });
    visual.run_until_parked();
    assert_eq!(
        modal.read_with(visual, |m, _| m.folder().to_owned()),
        "Bossers"
    );

    modal.update(visual, |m, cx| m.set_name("Uber", cx));
    assert!(modal.read_with(visual, SaveAsModal::can_submit));
    modal.update(visual, SaveAsModal::submit_save);
    visual.run_until_parked();

    assert!(!app.read_with(visual, |a, _| a.is_save_as_open()));
    assert_eq!(
        active_build_name(&session, visual).as_deref(),
        Some("Bossers/Uber")
    );
}

#[gpui::test]
fn xml_file_import_leaves_the_home_and_a_failed_import_keeps_it_with_the_error(
    cx: &mut TestAppContext,
) {
    let Some(fixture) = new_fixture("xml_files_flow") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let xml_path = fixture.root().join("exported.xml");
    let bad_path = fixture.root().join("bad.xml");
    assert!(std::fs::write(&bad_path, "not a build").is_ok());
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);

    session.update(visual, |s, cx| {
        s.run_edit(
            |session| session.update_notes("Exported note".to_owned()),
            cx,
        );
    });
    visual.run_until_parked();

    let Some(home) = open_builds_home(&app, visual) else {
        return;
    };

    let save_path = xml_path.clone();
    home.update(visual, BuildsHome::save_xml_file);
    visual.simulate_new_path_selection(move |_| Some(save_path.clone()));
    visual.run_until_parked();
    assert!(xml_path.exists());
    assert!(home.read_with(visual, |h, _| {
        h.banner()
            .is_some_and(|b| !b.is_error && b.message.starts_with("Exported build XML"))
    }));
    assert!(session.read_with(visual, |s, _| s.is_dirty()));

    // A dirty build asks first. The import then shows the imported build, not the home.
    let open_path = xml_path.clone();
    home.update(visual, BuildsHome::open_xml_file);
    visual.simulate_path_prompt_response(move |_| Some(vec![open_path.clone()]));
    visual.run_until_parked();
    assert!(!app.read_with(visual, |a, _| a.is_builds_home_open()));
    assert!(app.read_with(visual, |a, _| a.is_unsaved_prompt_open()));

    app.update_in(visual, |a, window, cx| {
        a.discard_pending_guard(window, cx);
    });
    visual.run_until_parked();
    assert!(!app.read_with(visual, |a, _| a.is_builds_home_open()));
    assert!(!session.read_with(visual, |s, _| s.is_dirty()));

    // A saved build imports at once and also leaves the home.
    session.update(visual, |s, cx| {
        s.save_build("Kept".to_owned(), |_, _| {}, cx);
    });
    visual.run_until_parked();
    let Some(home) = open_builds_home(&app, visual) else {
        return;
    };
    let open_path = xml_path.clone();
    home.update(visual, BuildsHome::open_xml_file);
    visual.simulate_path_prompt_response(move |_| Some(vec![open_path.clone()]));
    visual.run_until_parked();
    assert!(!app.read_with(visual, |a, _| a.is_unsaved_prompt_open()));
    assert!(!app.read_with(visual, |a, _| a.is_builds_home_open()));

    // A file that does not import keeps the home with the error. The imported build has no name,
    // so a save avoids the unsaved-changes prompt.
    session.update(visual, |s, cx| {
        s.save_build("Imported".to_owned(), |_, _| {}, cx);
    });
    visual.run_until_parked();
    let Some(home) = open_builds_home(&app, visual) else {
        return;
    };
    home.update(visual, BuildsHome::open_xml_file);
    visual.simulate_path_prompt_response(move |_| Some(vec![bad_path.clone()]));
    visual.run_until_parked();
    assert!(app.read_with(visual, |a, _| a.is_builds_home_open()));
    assert!(home.read_with(visual, |h, _| h.banner().is_some_and(|b| b.is_error)));
}

#[gpui::test]
fn unsaved_guard_saves_unnamed_build_via_save_as_before_continuing(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("guard_unnamed_save") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);

    session.update(visual, |s, cx| {
        s.run_edit(|session| session.update_notes("Keep me".to_owned()), cx);
    });
    visual.run_until_parked();

    app.update(visual, DesktopApp::request_new_build);
    visual.run_until_parked();
    assert!(app.read_with(visual, |a, _| a.is_unsaved_prompt_open()));

    app.update_in(visual, |a, window, cx| {
        a.save_and_complete_guard(window, cx);
    });
    visual.run_until_parked();
    assert!(app.read_with(visual, |a, _| a.is_save_as_open()));
    let Some(modal) = app.read_with(visual, |a, _| a.save_as_modal()) else {
        return;
    };
    modal.update(visual, |m, cx| {
        m.set_name("Saved Before New", cx);
        m.submit_save(cx);
    });
    visual.run_until_parked();

    assert!(!app.read_with(visual, |a, _| a.is_save_as_open()));
    assert!(!app.read_with(visual, |a, _| a.is_unsaved_prompt_open()));
    assert_eq!(active_build_name(&session, visual), None);
    assert!(!session.read_with(visual, |s, _| s.is_dirty()));
    let saved = session.read_with(visual, |s, _| {
        s.build_session().library().list_saved_builds()
    });
    assert!(
        saved
            .as_ref()
            .is_ok_and(|list| list.builds.iter().any(|b| b.path == "Saved Before New"))
    );
}
