//! Unit and GPUI tests for the rail, the recent-builds context menu, and multi-tool close/quit
//! prompts.

use gpui::{Entity, TestAppContext, VisualTestContext};
use pob_core::Game;

use super::menu::{rail_item_menu, recent_paths};
use super::{Page, ToolId};
use crate::DesktopApp;
use crate::actions::Quit;
use crate::atlas::tests::{
    START_NEIGHBOR_A, atlas_parts, click, click_node, open_two_windows, save_atlas_as, settle,
    show_atlas_tree, snapshot,
};
use crate::dialogs::unsaved_changes::DirtyDocument;
use crate::tabs::TabId;
use crate::tabs::test_shell::{open_atlas_test_shell, open_test_shell};
use crate::widgets::context_menu::test_support::{entry, labels, run};
use crate::windows;

#[test]
fn recent_paths_returns_top_three_newest_first() {
    let entries = [
        ("Old", Some(100)),
        ("NoTime", None),
        ("Newest", Some(500)),
        ("Tie/B", Some(300)),
        ("Tie/A", Some(300)),
    ];
    assert_eq!(
        recent_paths(entries),
        vec!["Newest".to_owned(), "Tie/A".to_owned(), "Tie/B".to_owned()]
    );
}

/// Opens an atlas tree with one allocated node, saved as `name` when given, and returns to the
/// Builds tool.
fn dirty_atlas_tree(app: &Entity<DesktopApp>, visual: &mut VisualTestContext, name: Option<&str>) {
    show_atlas_tree(app, visual);
    if let Some(name) = name {
        save_atlas_as(app, visual, name);
    }
    click_node(app, visual, START_NEIGHBOR_A);
    assert!(snapshot(app, visual).is_dirty);
    app.update_in(visual, |app, window, cx| {
        app.select_tool(ToolId::Builds, window, cx);
    });
    settle(visual);
}

#[test]
fn rail_tooltips_show_platform_shortcut() {
    let mod_key = if cfg!(target_os = "macos") {
        "⌘"
    } else {
        "Ctrl+"
    };
    assert_eq!(Page::Tab(TabId::Tree).tooltip(), format!("Tree {mod_key}1"));
    assert_eq!(Page::Atlas.tooltip(), format!("Atlas {mod_key}9"));
    assert_eq!(Page::Builds.tooltip(), "All builds");
}

#[gpui::test]
fn the_rail_collapses_to_its_icons_in_every_window_and_the_app_remembers_it(
    cx: &mut TestAppContext,
) {
    let Some((_fixture, (app, _, mut first), (_, _, mut second))) =
        open_two_windows("rail_collapse", cx)
    else {
        return;
    };
    let width = |visual: &mut VisualTestContext| {
        settle(visual);
        visual
            .debug_bounds("rail")
            .map(|bounds| f32::from(bounds.size.width))
    };
    let remembered = |visual: &VisualTestContext| {
        app.read_with(visual, |app, cx| {
            app.session().read(cx).build_session().rail_expanded()
        })
    };
    assert_eq!(width(&mut first), Some(172.), "the rail starts expanded");
    let icon_left = first.debug_bounds("rail-item-build").map(|b| b.left());

    click(&mut first, "rail-toggle");
    assert_eq!(width(&mut first), Some(54.));
    assert_eq!(width(&mut second), Some(54.));
    assert!(!remembered(&first));
    assert_eq!(
        first.debug_bounds("rail-item-build").map(|b| b.left()),
        icon_left,
        "the icons of the tools do not move"
    );

    // The icons still open the pages.
    click(&mut first, "rail-item-calcs");
    assert_eq!(
        app.read_with(&first, |app, _| app.active_tab()),
        Some(TabId::Calcs)
    );

    first.simulate_keystrokes("secondary-b");
    assert_eq!(width(&mut first), Some(172.));
    assert_eq!(width(&mut second), Some(172.));
    assert!(remembered(&first));
}

#[gpui::test]
fn a_collapsed_rail_names_a_tool_in_its_tooltip(cx: &mut TestAppContext) {
    let Some(mut shell) = open_test_shell("rail_collapse_tooltip", (1280., 800.), cx) else {
        return;
    };
    click(shell.cx, "rail-toggle");
    shell.rest_on("rail-item-build");
    assert!(shell.cx.debug_bounds("tooltip-Build").is_some());
}

#[gpui::test]
fn combined_close_prompt_handles_two_dirty_tools_save_cancel_and_discard(cx: &mut TestAppContext) {
    let Some(shell) = open_atlas_test_shell("rail_two_dirty_tools", (1280., 800.), cx) else {
        return;
    };
    let app = shell.app;
    let session = shell.session;
    let visual = shell.cx;

    // Make Builds named and dirty, and the named atlas tree dirty.
    session.update(visual, |s, cx| {
        s.save_build("Main Build".to_owned(), |_, _| {}, cx);
    });
    visual.run_until_parked();
    session.update(visual, |s, cx| {
        s.run_edit(|session| session.update_notes("Edited".to_owned()), cx);
    });
    visual.run_until_parked();
    dirty_atlas_tree(&app, visual, Some("Boss Rush"));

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
                game: Game::Poe1,
                tool: ToolId::Builds,
                name: Some("Main Build".to_owned()),
            },
            DirtyDocument {
                game: Game::Poe1,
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
    assert!(!app.read_with(visual, |app, cx| app.is_tool_dirty(ToolId::Atlas, cx)));
    let (controller, _) = atlas_parts(&app, visual);
    let saved = controller.read_with(visual, |c, _| {
        c.session().library().load_atlas_tree("Boss Rush")
    });
    assert_eq!(
        saved.ok().map(|tree| tree.allocated_points()),
        Some(1),
        "Save wrote the edit of the atlas tree"
    );
}

#[gpui::test]
fn combined_close_prompt_with_unnamed_build_and_dirty_atlas_opens_save_as_and_discards_all(
    cx: &mut TestAppContext,
) {
    let Some(shell) = open_atlas_test_shell("rail_two_dirty_unnamed", (1280., 800.), cx) else {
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
    dirty_atlas_tree(&app, visual, None);

    // Save opens Save As for the unnamed build; canceling Save As cancels the whole guard.
    assert!(!visual.simulate_close());
    visual.run_until_parked();
    click(visual, "unsaved-save");
    assert!(app.read_with(visual, |app, _| app.is_save_as_open()));
    app.update(visual, DesktopApp::cancel_pending_guard);
    app.update(visual, DesktopApp::close_shell_dialog);
    visual.run_until_parked();
    assert!(app.read_with(visual, |app, cx| app.is_tool_dirty(ToolId::Atlas, cx)));

    // Don't Save discards both without saving Atlas.
    assert!(!visual.simulate_close());
    visual.run_until_parked();
    click(visual, "unsaved-discard");
    assert!(!app.read_with(visual, |app, _| app.is_unsaved_prompt_open()));
    let (controller, _) = atlas_parts(&app, visual);
    let listed = controller.read_with(visual, |c, _| c.session().library().list_atlas_trees());
    assert_eq!(listed.map(|list| list.trees.len()).ok(), Some(0));
}

#[gpui::test]
fn combined_close_prompt_names_an_unnamed_atlas_tree_with_save_as(cx: &mut TestAppContext) {
    let Some(shell) = open_atlas_test_shell("rail_unnamed_atlas_save", (1280., 800.), cx) else {
        return;
    };
    let (app, visual) = (shell.app, shell.cx);
    dirty_atlas_tree(&app, visual, None);

    // Only the atlas tree is dirty: Save names it in Save As, then the window closes.
    assert!(!visual.simulate_close());
    visual.run_until_parked();
    let dirty = app.read_with(visual, DesktopApp::pending_guard_dirty_documents);
    assert_eq!(
        dirty,
        vec![DirtyDocument {
            game: Game::Poe1,
            tool: ToolId::Atlas,
            name: None,
        }]
    );
    click(visual, "unsaved-save");
    let modal = app.read_with(visual, |app, _| app.save_as_modal());
    let Some(modal) = modal else {
        unreachable!("Save As names the atlas tree");
    };
    modal.update(visual, |m, cx| m.set_name("Expedition", cx));
    modal.update(visual, crate::dialogs::save_as::SaveAsModal::submit_save);
    visual.run_until_parked();
    assert!(!app.read_with(visual, |app, _| app.is_unsaved_prompt_open()));
    let (controller, _) = atlas_parts(&app, visual);
    let saved = controller.read_with(visual, |c, _| c.saved_name().map(str::to_owned));
    assert_eq!(saved.as_deref(), Some("Expedition"));
}

#[gpui::test]
fn quit_revision_reprompts_window_when_atlas_changes_after_agreement(cx: &mut TestAppContext) {
    let Some((_fixture, (app1, _, mut v1), (app2, session2, mut v2))) =
        open_two_windows("rail_quit_revision_atlas", cx)
    else {
        return;
    };

    dirty_atlas_tree(&app1, &mut v1, None);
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
    let (controller, _) = atlas_parts(&app1, &v1);
    controller.update(
        &mut v1,
        crate::atlas::controller::AtlasController::add_loadout,
    );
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
fn active_click_on_atlas_opens_its_home_and_returns_to_the_tree(cx: &mut TestAppContext) {
    let Some(shell) = open_atlas_test_shell("rail_atlas_home_toggle", (1280., 800.), cx) else {
        return;
    };
    let app = shell.app;
    let visual = shell.cx;

    // The Atlas tool opens on its new unsaved atlas tree.
    click(visual, "rail-item-atlas");
    assert_eq!(
        app.read_with(visual, |app, _| app.active_tool()),
        Some(ToolId::Atlas)
    );
    assert!(!app.read_with(visual, |app, _| app.is_tool_home_open(ToolId::Atlas)));
    save_atlas_as(&app, visual, "Boss Rush");
    assert_eq!(visual.window_title().as_deref(), Some("Boss Rush · w1"));

    // Clicking active Atlas opens home, then returns to the tree.
    click(visual, "rail-item-atlas");
    assert!(app.read_with(visual, |app, _| app.is_tool_home_open(ToolId::Atlas)));

    click(visual, "rail-item-atlas");
    assert!(!app.read_with(visual, |app, _| app.is_tool_home_open(ToolId::Atlas)));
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
    assert_eq!(builds_labels[1], "All builds");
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

    // Clicking "All builds" opens Builds home.
    assert!(run(&builds_menu, "All builds", visual).is_ok());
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

    // Without saved atlas trees, the Atlas menu has no Recent group.
    let atlas_menu = visual.update(|_, cx| rail_item_menu(ToolId::Atlas, &app.downgrade(), cx));
    assert_eq!(
        labels(&atlas_menu),
        vec![
            "New atlas tree",
            "All atlas trees",
            "|",
            "Open in new window"
        ]
    );
    assert!(entry(&atlas_menu, "New atlas tree").is_ok_and(|item| !item.is_disabled()));
}

#[gpui::test]
fn atlas_rail_menu_starts_new_trees_and_opens_recent_ones(cx: &mut TestAppContext) {
    let Some(shell) = open_atlas_test_shell("rail_atlas_menu", (1280., 800.), cx) else {
        return;
    };
    let (app, visual) = (shell.app, shell.cx);
    let menu = visual.update(|_, cx| rail_item_menu(ToolId::Atlas, &app.downgrade(), cx));
    assert!(run(&menu, "New atlas tree", visual).is_ok());
    settle(visual);
    assert_eq!(
        app.read_with(visual, |app, _| app.active_tool()),
        Some(ToolId::Atlas)
    );
    assert_eq!(snapshot(&app, visual).saved_name, None);
    save_atlas_as(&app, visual, "Ritual");

    let menu = visual.update(|_, cx| rail_item_menu(ToolId::Atlas, &app.downgrade(), cx));
    assert_eq!(
        labels(&menu),
        vec![
            "New atlas tree",
            "All atlas trees",
            "|",
            "Recent",
            "Ritual",
            "|",
            "Open in new window"
        ]
    );
    assert!(run(&menu, "New atlas tree", visual).is_ok());
    settle(visual);
    assert_eq!(snapshot(&app, visual).saved_name, None);
    let menu = visual.update(|_, cx| rail_item_menu(ToolId::Atlas, &app.downgrade(), cx));
    assert!(run(&menu, "Ritual", visual).is_ok());
    settle(visual);
    assert_eq!(snapshot(&app, visual).saved_name.as_deref(), Some("Ritual"));
}
