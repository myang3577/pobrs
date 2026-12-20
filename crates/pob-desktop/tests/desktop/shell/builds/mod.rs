//! GPUI interaction tests for `BuildsModal`, `SaveAsModal`, XML file prompts, unnamed build
//! quick-save (`Ctrl/Cmd+S`), and guarded unnamed-build saving (`UnsavedChanges` / `SaveAndClose`).

mod game_version;
mod keys;
mod menus;
mod similar;
mod user_folder;

use gpui::{ClipboardItem, Entity, Modifiers, TestAppContext, VisualTestContext};
use pob_build::SavedKind;
use pob_desktop::actions::Save;
use pob_desktop::dialogs::builds::BuildsModal;
use pob_desktop::dialogs::builds::rules::SelectedRow;
use pob_desktop::{DesktopApp, SessionController};

use super::{open_shell, write_both_games};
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

fn expect_builds_modal(
    app: &Entity<DesktopApp>,
    visual: &mut VisualTestContext,
) -> Option<Entity<BuildsModal>> {
    visual.run_until_parked();
    assert!(app.read_with(visual, |a, _| a.is_builds_open()));
    let modal = app.read_with(visual, |a, _| a.builds_modal());
    assert!(modal.is_some(), "the Builds dialog opens");
    modal
}

/// The paths of the rows that the list shows.
pub(crate) fn visible_paths(
    modal: &Entity<BuildsModal>,
    visual: &VisualTestContext,
) -> Vec<String> {
    modal.read_with(visual, |m, _| {
        m.visible_rows().into_iter().map(|row| row.path).collect()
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

pub(crate) fn open_builds_modal(
    app: &Entity<DesktopApp>,
    visual: &mut VisualTestContext,
) -> Option<Entity<BuildsModal>> {
    app.update_in(visual, |a, window, cx| {
        a.open_builds_dialog(None, window, cx);
    });
    expect_builds_modal(app, visual)
}

#[gpui::test]
fn builds_dialog_folders_search_and_active_rename_work(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("builds_folders_flow") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);

    // Save action on unnamed build opens Saved builds.
    visual.dispatch_action(Save);
    let Some(modal) = expect_builds_modal(&app, visual) else {
        return;
    };

    // Create folder "Boss", open it (empty), save "Uber" inside -> "Boss/Uber".
    modal.update_in(visual, |m, window, cx| {
        m.open_new_folder(window, cx);
        assert_eq!(m.pending_label(), Some("New Folder"));
        m.set_pending_name("  Boss  ", cx);
        m.submit_pending(window, cx);
    });
    visual.run_until_parked();
    assert_eq!(modal.read_with(visual, |m, _| m.visible_rows().len()), 1);

    modal.update(visual, |m, cx| {
        m.open_row(
            SelectedRow {
                kind: SavedKind::Folder,
                path: "Boss".to_owned(),
            },
            cx,
        );
    });
    visual.run_until_parked();
    assert_eq!(
        modal.read_with(visual, |m, _| m.open_folder().to_owned()),
        "Boss"
    );
    assert!(modal.read_with(visual, |m, _| m.visible_rows().is_empty()));

    modal.update_in(visual, |m, window, cx| {
        m.set_save_name("Uber", cx);
        assert_eq!(m.save_button_label(cx), "Save");
        m.submit_save_form(window, cx);
    });
    visual.run_until_parked();
    assert_eq!(
        active_build_name(&session, visual).as_deref(),
        Some("Boss/Uber")
    );

    // Typing a different name switches the submit button to "Save As".
    modal.update(visual, |m, cx| m.set_save_name("Uber2", cx));
    assert_eq!(
        modal.read_with(visual, BuildsModal::save_button_label),
        "Save As"
    );

    // Navigate to root -> Boss/Uber hidden until recursive search finds it.
    modal.update(visual, |m, cx| m.navigate_breadcrumb(String::new(), cx));
    modal.update(visual, |m, cx| m.set_search("uber", cx));
    let found = visible_paths(&modal, visual);
    assert_eq!(found, vec!["Boss/Uber"]);

    // Rename active build; active_build_name follows and remains clean.
    modal.update_in(visual, |m, window, cx| {
        m.start_row_action(
            SelectedRow {
                kind: SavedKind::Build,
                path: "Boss/Uber".to_owned(),
            },
            "rename",
            window,
            cx,
        );
        assert_eq!(m.pending_label(), Some("Rename Build"));
        m.set_pending_name("Pinnacle", cx);
        m.submit_pending(window, cx);
    });
    visual.run_until_parked();
    assert_eq!(
        active_build_name(&session, visual).as_deref(),
        Some("Boss/Pinnacle")
    );
    assert!(!session.read_with(visual, |s, _| s.is_dirty()));
}

#[gpui::test]
fn builds_dialog_clipboard_and_folder_delete_rules_work(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("builds_clip_delete") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);

    save_library(&session, visual, &["Boss", "EmptyDir"], &["Boss/Pinnacle"]);
    visual.run_until_parked();

    let Some(modal) = open_builds_modal(&app, visual) else {
        return;
    };

    // Cutting folder Boss and pasting inside Boss reports an error banner.
    modal.update_in(visual, |m, window, cx| {
        m.navigate_breadcrumb(String::new(), cx);
        m.set_clipboard(
            true,
            SelectedRow {
                kind: SavedKind::Folder,
                path: "Boss".to_owned(),
            },
            cx,
        );
        m.open_row(
            SelectedRow {
                kind: SavedKind::Folder,
                path: "Boss".to_owned(),
            },
            cx,
        );
        m.paste_clipboard(window, cx);
    });
    visual.run_until_parked();
    assert_eq!(
        modal.read_with(visual, |m, _| m.banner().map(|b| b.message.clone())),
        Some("A folder cannot be moved into itself.".to_owned())
    );

    // Empty folder deletes immediately; non-empty folder opens Confirm Folder Delete.
    modal.update_in(visual, |m, window, cx| {
        m.navigate_breadcrumb(String::new(), cx);
        m.start_row_action(
            SelectedRow {
                kind: SavedKind::Folder,
                path: "EmptyDir".to_owned(),
            },
            "delete",
            window,
            cx,
        );
    });
    visual.run_until_parked();
    assert!(modal.read_with(visual, |m, _| m.pending_label().is_none()));

    modal.update_in(visual, |m, window, cx| {
        m.start_row_action(
            SelectedRow {
                kind: SavedKind::Folder,
                path: "Boss".to_owned(),
            },
            "delete",
            window,
            cx,
        );
    });
    assert_eq!(
        modal.read_with(visual, |m, _| m.pending_label()),
        Some("Confirm Folder Delete")
    );
    modal.update_in(visual, BuildsModal::submit_pending);
    visual.run_until_parked();
    assert_eq!(active_build_name(&session, visual), None);
    assert!(session.read_with(visual, |s, _| s.is_dirty()));
}

#[gpui::test]
fn paste_in_builds_search_types_text_and_keeps_the_cut_build(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("builds_search_paste") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);

    save_library(&session, visual, &["Acts"], &["Pinnacle"]);
    visual.run_until_parked();
    let Some(modal) = open_builds_modal(&app, visual) else {
        return;
    };
    let pinnacle = SelectedRow {
        kind: SavedKind::Build,
        path: "Pinnacle".to_owned(),
    };
    let acts = SelectedRow {
        kind: SavedKind::Folder,
        path: "Acts".to_owned(),
    };
    modal.update(visual, |m, cx| {
        m.set_clipboard(true, pinnacle, cx);
        m.open_row(acts, cx);
    });
    visual.run_until_parked();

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
    modal.update(visual, |m, cx| m.navigate_breadcrumb(String::new(), cx));
    let paths = visible_paths(&modal, visual);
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
    assert_eq!(
        modal.read_with(visual, pob_desktop::dialogs::save_as::SaveAsModal::name),
        "Starter"
    );
    assert!(modal.read_with(
        visual,
        pob_desktop::dialogs::save_as::SaveAsModal::is_duplicate
    ));
    assert!(!modal.read_with(
        visual,
        pob_desktop::dialogs::save_as::SaveAsModal::can_submit
    ));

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
    assert!(modal.read_with(
        visual,
        pob_desktop::dialogs::save_as::SaveAsModal::can_submit
    ));
    modal.update(
        visual,
        pob_desktop::dialogs::save_as::SaveAsModal::submit_save,
    );
    visual.run_until_parked();

    assert!(!app.read_with(visual, |a, _| a.is_save_as_open()));
    assert_eq!(
        active_build_name(&session, visual).as_deref(),
        Some("Bossers/Uber")
    );
}

#[gpui::test]
fn xml_file_export_import_and_dirty_guard_reopen_builds_with_banner(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("xml_files_flow") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let xml_path = fixture.root().join("exported.xml");
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);

    session.update(visual, |s, cx| {
        s.run_edit(
            |session| session.update_notes("Exported note".to_owned()),
            cx,
        );
    });
    visual.run_until_parked();

    let Some(modal) = open_builds_modal(&app, visual) else {
        return;
    };

    let save_path = xml_path.clone();
    modal.update(visual, BuildsModal::save_xml_file);
    visual.simulate_new_path_selection(move |_| Some(save_path.clone()));
    visual.run_until_parked();
    assert!(xml_path.exists());
    assert!(modal.read_with(visual, |m, _| {
        m.banner()
            .is_some_and(|b| !b.is_error && b.message.starts_with("Exported build XML"))
    }));
    assert!(session.read_with(visual, |s, _| s.is_dirty()));

    let open_path = xml_path.clone();
    modal.update(visual, BuildsModal::open_xml_file);
    visual.simulate_path_prompt_response(move |_| Some(vec![open_path.clone()]));
    visual.run_until_parked();
    assert!(!app.read_with(visual, |a, _| a.is_builds_open()));
    assert!(app.read_with(visual, |a, _| a.is_unsaved_prompt_open()));

    app.update_in(visual, |a, window, cx| {
        a.discard_pending_guard(window, cx);
    });
    visual.run_until_parked();
    assert!(app.read_with(visual, |a, _| a.is_builds_open()));
    let reopened = app.read_with(visual, |a, _| a.builds_modal());
    assert!(reopened.is_some(), "the Builds dialog opens again");
    let Some(reopened) = reopened else {
        return;
    };
    assert!(reopened.read_with(visual, |m, _| {
        m.banner()
            .is_some_and(|b| !b.is_error && b.message.starts_with("Imported PoE 1"))
    }));
}

#[gpui::test]
fn unsaved_guard_saves_unnamed_build_via_builds_dialog_before_continuing(cx: &mut TestAppContext) {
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
    let Some(modal) = expect_builds_modal(&app, visual) else {
        return;
    };
    modal.update_in(visual, |m, window, cx| {
        m.set_save_name("Saved Before New", cx);
        m.submit_save_form(window, cx);
    });
    visual.run_until_parked();

    assert!(!app.read_with(visual, |a, _| a.is_builds_open()));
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
