//! Unit and GPUI tests for the tool rail, recent-builds context menu, and multi-tool close/quit
//! prompts.

use gpui::{Modifiers, TestAppContext, VisualTestContext};
use pob_build::SavedBuildEntry;
use pob_core::Game;

use super::ToolId;
use super::menu::{rail_item_menu, recent_build_paths};
use crate::actions::Quit;
use crate::dialogs::unsaved_changes::DirtyDocument;
use crate::tabs::test_shell::open_test_shell;
use crate::tabs::test_support::{
    init_app, new_fixture, offline, open_app_window, write_both_games,
};
use crate::widgets::context_menu::test_support::{entry, labels, run};
use crate::windows;
use crate::{DesktopApp, StartupBuild};

fn build_entry(path: &str, modified: Option<u64>) -> SavedBuildEntry {
    SavedBuildEntry {
        path: path.to_owned(),
        game: Some(Game::Poe1),
        level: Some(90),
        class_name: Some("Marauder".to_owned()),
        ascend_class_name: None,
        modified,
    }
}

#[test]
fn recent_builds_returns_top_three_newest_first() {
    let entries = [
        build_entry("Old", Some(100)),
        build_entry("NoTime", None),
        build_entry("Newest", Some(500)),
        build_entry("Tie/B", Some(300)),
        build_entry("Tie/A", Some(300)),
    ];
    assert_eq!(
        recent_build_paths(&entries),
        vec!["Newest".to_owned(), "Tie/A".to_owned(), "Tie/B".to_owned()]
    );
}

#[test]
fn rail_tooltips_show_platform_shortcut() {
    if cfg!(target_os = "macos") {
        assert_eq!(ToolId::Builds.tooltip().as_ref(), "Builds ⌘1");
        assert_eq!(ToolId::Atlas.tooltip().as_ref(), "Atlas ⌘2");
    } else {
        assert_eq!(ToolId::Builds.tooltip().as_ref(), "Builds Ctrl+1");
        assert_eq!(ToolId::Atlas.tooltip().as_ref(), "Atlas Ctrl+2");
    }
}

fn click(visual: &mut VisualTestContext, selector: &'static str) {
    let _ = visual.refresh();
    let bounds = visual.debug_bounds(selector);
    assert!(bounds.is_some(), "{selector} must render");
    if let Some(bounds) = bounds {
        visual.simulate_click(bounds.center(), Modifiers::default());
    }
    visual.run_until_parked();
}

fn open_isolated_window(
    cx: &mut TestAppContext,
) -> (
    gpui::Entity<DesktopApp>,
    gpui::Entity<crate::SessionController>,
    VisualTestContext,
) {
    let (app, session, visual) = open_app_window(Game::Poe1, StartupBuild::New, cx);
    let handle = visual.update(|window, _| window.window_handle());
    (app, session, VisualTestContext::from_window(handle, cx))
}

#[gpui::test]
fn combined_close_prompt_handles_two_dirty_tools_save_cancel_and_discard(cx: &mut TestAppContext) {
    let Some(shell) = open_test_shell("rail_two_dirty_tools", (1280., 800.), cx) else {
        return;
    };
    let app = shell.app;
    let session = shell.session;
    let visual = shell.cx;

    // Make Builds named and dirty, and Atlas dirty via the test stub.
    session.update(visual, |s, cx| {
        s.save_build("Main Build".to_owned(), |_, _| {}, cx);
    });
    visual.run_until_parked();
    session.update(visual, |s, cx| {
        s.run_edit(|session| session.update_notes("Edited".to_owned()), cx);
    });
    visual.run_until_parked();
    app.update_in(visual, |app, window, cx| {
        app.set_test_atlas_doc(Some("Boss Rush".to_owned()), true, window, cx);
    });
    visual.run_until_parked();
    let _ = visual.refresh();

    // Both dirty dots show on the rail.
    assert!(visual.debug_bounds("rail-dirty-builds").is_some());
    assert!(visual.debug_bounds("rail-dirty-atlas").is_some());

    // Closing asks once and lists both dirty documents.
    assert!(!visual.simulate_close());
    visual.run_until_parked();
    let _ = visual.refresh();
    assert!(app.read_with(visual, |app, _| app.is_unsaved_prompt_open()));
    assert!(visual.debug_bounds("unsaved-dirty-list").is_some());
    let dirty = app.read_with(visual, DesktopApp::pending_guard_dirty_documents);
    assert_eq!(
        dirty,
        vec![
            DirtyDocument {
                tool: ToolId::Builds,
                name: Some("Main Build".to_owned()),
            },
            DirtyDocument {
                tool: ToolId::Atlas,
                name: Some("Boss Rush".to_owned()),
            },
        ]
    );

    // Cancel keeps both dirty documents and leaves the window open.
    click(visual, "unsaved-cancel");
    assert!(!app.read_with(visual, |app, _| app.is_unsaved_prompt_open()));
    assert!(app.read_with(visual, |app, cx| app.is_tool_dirty(ToolId::Builds, cx)));
    assert!(app.read_with(visual, |app, cx| app.is_tool_dirty(ToolId::Atlas, cx)));

    // Close again and click Save: saves both tools and closes the window.
    assert!(!visual.simulate_close());
    visual.run_until_parked();
    click(visual, "unsaved-save");
    assert!(!app.read_with(visual, |app, _| app.is_unsaved_prompt_open()));
    assert!(!session.read_with(visual, |s, _| s.is_dirty()));
    assert_eq!(
        app.read_with(visual, |app, _| app.test_atlas_save_count()),
        1
    );
    assert!(!app.read_with(visual, |app, cx| app.is_tool_dirty(ToolId::Atlas, cx)));
}

#[gpui::test]
fn combined_close_prompt_with_unnamed_build_and_dirty_atlas_opens_save_as_and_discards_all(
    cx: &mut TestAppContext,
) {
    let Some(shell) = open_test_shell("rail_two_dirty_unnamed", (1280., 800.), cx) else {
        return;
    };
    let app = shell.app;
    let session = shell.session;
    let visual = shell.cx;

    session.update(visual, |s, cx| {
        s.run_edit(
            |session| session.update_notes("Unnamed edit".to_owned()),
            cx,
        );
    });
    visual.run_until_parked();
    app.update_in(visual, |app, window, cx| {
        app.set_test_atlas_doc(None, true, window, cx);
    });
    visual.run_until_parked();

    // Save opens Save As for the unnamed build; canceling Save As cancels the whole guard.
    assert!(!visual.simulate_close());
    visual.run_until_parked();
    click(visual, "unsaved-save");
    assert!(app.read_with(visual, |app, _| app.is_save_as_open()));
    app.update(visual, DesktopApp::cancel_pending_guard);
    app.update(visual, DesktopApp::close_shell_dialog);
    visual.run_until_parked();
    assert_eq!(
        app.read_with(visual, |app, _| app.test_atlas_save_count()),
        0
    );
    assert!(app.read_with(visual, |app, cx| app.is_tool_dirty(ToolId::Atlas, cx)));

    // Don't Save discards both without saving Atlas.
    assert!(!visual.simulate_close());
    visual.run_until_parked();
    click(visual, "unsaved-discard");
    assert!(!app.read_with(visual, |app, _| app.is_unsaved_prompt_open()));
    assert_eq!(
        app.read_with(visual, |app, _| app.test_atlas_save_count()),
        0
    );
}

#[gpui::test]
fn quit_revision_reprompts_window_when_atlas_changes_after_agreement(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("rail_quit_revision_atlas") else {
        return;
    };
    let _sessions = init_app(&fixture, write_both_games(&fixture), offline(), cx);
    let (app1, _, mut v1) = open_isolated_window(cx);
    let (app2, session2, mut v2) = open_isolated_window(cx);

    app1.update_in(&mut v1, |app, window, cx| {
        app.set_test_atlas_doc(Some("Delirium".to_owned()), true, window, cx);
    });
    v1.run_until_parked();
    session2.update(&mut v2, |s, cx| {
        s.run_edit(|session| session.update_notes("Dirty build".to_owned()), cx);
    });
    v2.run_until_parked();

    v1.dispatch_action(Quit);
    cx.run_until_parked();
    assert!(app1.read_with(&v1, |app, _| app.is_unsaved_prompt_open()));
    assert!(!app2.read_with(&v2, |app, _| app.is_unsaved_prompt_open()));

    // Window 1 agrees (Don't Save); Window 2 asks next.
    app1.update_in(&mut v1, |app, window, cx| {
        app.discard_pending_guard(window, cx);
    });
    cx.run_until_parked();
    assert!(!app1.read_with(&v1, |app, _| app.is_unsaved_prompt_open()));
    assert!(app2.read_with(&v2, |app, _| app.is_unsaved_prompt_open()));

    // Atlas changes in Window 1 before Window 2 answers, invalidating Window 1's QuitRevision.
    app1.update_in(&mut v1, |app, window, cx| {
        app.mark_test_atlas_dirty(window, cx);
    });
    v1.run_until_parked();

    // Window 2 agrees; quit must re-prompt Window 1 instead of quitting.
    app2.update_in(&mut v2, |app, window, cx| {
        app.discard_pending_guard(window, cx);
    });
    cx.run_until_parked();
    assert!(!cx.update(|cx| windows::is_quitting(cx)));
    assert!(app1.read_with(&v1, |app, _| app.is_unsaved_prompt_open()));

    // Window 1 agrees again; now both windows match their approved revisions and the app quits.
    app1.update_in(&mut v1, |app, window, cx| {
        app.discard_pending_guard(window, cx);
    });
    cx.run_until_parked();
    assert!(cx.update(|cx| windows::is_quitting(cx)));
}

#[gpui::test]
fn active_click_on_atlas_returns_to_document_when_one_is_open(cx: &mut TestAppContext) {
    let Some(shell) = open_test_shell("rail_atlas_home_toggle", (1280., 800.), cx) else {
        return;
    };
    let app = shell.app;
    let visual = shell.cx;

    click(visual, "rail-item-atlas");
    assert_eq!(
        app.read_with(visual, |app, _| app.active_tool()),
        ToolId::Atlas
    );
    assert!(app.read_with(visual, |app, _| app.is_tool_home_open(ToolId::Atlas)));

    // Without a document, clicking active Atlas keeps home open.
    click(visual, "rail-item-atlas");
    assert!(app.read_with(visual, |app, _| app.is_tool_home_open(ToolId::Atlas)));

    // With a document, clicking active Atlas returns to the document, then reopens home.
    app.update_in(visual, |app, window, cx| {
        app.set_test_atlas_doc(Some("Boss Rush".to_owned()), false, window, cx);
    });
    visual.run_until_parked();
    assert_eq!(visual.window_title().as_deref(), Some("Boss Rush · w1"));

    click(visual, "rail-item-atlas");
    assert!(!app.read_with(visual, |app, _| app.is_tool_home_open(ToolId::Atlas)));

    click(visual, "rail-item-atlas");
    assert!(app.read_with(visual, |app, _| app.is_tool_home_open(ToolId::Atlas)));
}

#[gpui::test]
fn rail_context_menu_lists_new_home_recent_and_new_window(cx: &mut TestAppContext) {
    let Some(shell) = open_test_shell("rail_context_menu", (1280., 800.), cx) else {
        return;
    };
    let app = shell.app;
    let session = shell.session;
    let visual = shell.cx;

    for name in ["Alpha", "Beta", "Gamma", "Delta"] {
        session.update(visual, |s, cx| {
            s.save_build(name.to_owned(), |_, _| {}, cx);
        });
        visual.run_until_parked();
    }

    let builds_menu = visual.update(|_, cx| rail_item_menu(ToolId::Builds, &app.downgrade(), cx));
    let builds_labels = labels(&builds_menu);
    assert_eq!(builds_labels[0], "New build");
    assert_eq!(builds_labels[1], "Builds home");
    assert_eq!(builds_labels[2], "|");
    assert_eq!(builds_labels[3], "Recent");
    assert!(entry(&builds_menu, "Recent").is_ok_and(rubigo::MenuItem::is_disabled));
    assert_eq!(
        builds_labels.len(),
        9,
        "3 recent items + separator + Open in new window"
    );
    assert_eq!(builds_labels[7], "|");
    assert_eq!(builds_labels[8], "Open in new window");

    // Clicking "Builds home" opens Builds home.
    assert!(run(&builds_menu, "Builds home", visual).is_ok());
    assert!(app.read_with(visual, |app, _| app.is_builds_home_open()));

    // Clicking a recent build loads it and closes Builds home.
    let recent_name = builds_labels[4].to_owned();
    let builds_menu = visual.update(|_, cx| rail_item_menu(ToolId::Builds, &app.downgrade(), cx));
    assert!(run(&builds_menu, &recent_name, visual).is_ok());
    assert!(!app.read_with(visual, |app, _| app.is_builds_home_open()));
    let loaded = session.read_with(visual, |s, _| {
        s.build().and_then(|b| b.session.active_build_name.clone())
    });
    assert_eq!(loaded.as_deref(), Some(recent_name.as_str()));

    // Atlas menu has disabled New atlas tree, Atlas home, and Open in new window (no Recent).
    let atlas_menu = visual.update(|_, cx| rail_item_menu(ToolId::Atlas, &app.downgrade(), cx));
    assert_eq!(
        labels(&atlas_menu),
        vec!["New atlas tree", "Atlas home", "|", "Open in new window"]
    );
    assert!(entry(&atlas_menu, "New atlas tree").is_ok_and(rubigo::MenuItem::is_disabled));
}
