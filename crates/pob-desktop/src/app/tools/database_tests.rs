//! Tests for the Database page in the window of the app.

use gpui::{TestAppContext, VisualTestContext};

use crate::DesktopApp;
use crate::actions::{CloseBuild, CopyObject, FocusSearch, Save, Undo};
use crate::atlas::tests::click;
use crate::dialogs::quick_switcher::SwitcherGroup;
use crate::rail::Page;
use crate::tabs::TabId;
use crate::tabs::test_shell::open_test_shell;

#[gpui::test]
fn the_rail_opens_the_page_and_the_build_stays_as_it_was(cx: &mut TestAppContext) {
    let Some(shell) = open_test_shell("database_rail", (1280., 900.), cx) else {
        return;
    };
    click(shell.cx, "rail-item-skills");
    click(shell.cx, "rail-item-database");
    let page = |cx: &mut VisualTestContext| shell.app.read_with(cx, |app, _| app.active_page());
    assert_eq!(page(shell.cx), Some(Page::Database));
    assert!(shell.cx.debug_bounds("database-page").is_some());
    let title = shell.cx.window_title().unwrap_or_default();
    assert!(title.starts_with("Database · "), "{title}");

    shell.cx.dispatch_action(Undo);
    shell.cx.dispatch_action(Save);
    shell.cx.dispatch_action(CopyObject);
    shell.cx.dispatch_action(CloseBuild);
    shell.cx.run_until_parked();
    assert_eq!(page(shell.cx), Some(Page::Database));
    assert!(!shell.app.read_with(shell.cx, DesktopApp::has_open_modal));

    click(shell.cx, "rail-item-build");
    assert_eq!(page(shell.cx), Some(Page::Tab(TabId::Skills)));
}

#[gpui::test]
fn the_database_shows_in_the_quick_switcher_only_with_a_search(cx: &mut TestAppContext) {
    let Some(shell) = open_test_shell("database_switcher_rows", (1280., 900.), cx) else {
        return;
    };
    let has_database = |cx: &mut VisualTestContext| {
        shell.app.read_with(cx, |app, cx| {
            app.quick_switcher().is_some_and(|switcher| {
                let groups = switcher.read(cx).shown_groups();
                groups
                    .iter()
                    .any(|group| matches!(group, SwitcherGroup::Database(_)))
            })
        })
    };
    shell.cx.simulate_keystrokes("secondary-k");
    shell.cx.run_until_parked();
    assert!(!has_database(shell.cx));
    shell.cx.simulate_input("a");
    shell.cx.run_until_parked();
    assert!(has_database(shell.cx));
}

#[gpui::test]
fn the_search_has_the_focus_and_the_search_command_returns_to_it(cx: &mut TestAppContext) {
    let Some(shell) = open_test_shell("database_search", (1280., 900.), cx) else {
        return;
    };
    click(shell.cx, "rail-item-database");
    click(shell.cx, "database-all-Passives");
    shell.cx.simulate_input("ar");
    click(shell.cx, "database-category-Bases");
    shell.cx.dispatch_action(FocusSearch);
    shell.cx.simulate_input("c");
    let search = shell.app.read_with(shell.cx, |app, cx| {
        let page = app.database_page.as_ref();
        page.map(|page| page.read(cx).search_text(cx))
    });
    assert_eq!(search.as_deref(), Some("arc"));
}
