//! Tests for Back and Forward in the window of the app.

use gpui::{Modifiers, MouseButton, NavigationDirection, TestAppContext, VisualTestContext};
use pob_core::Game;

use crate::DesktopApp;
use crate::actions::{GoBack, ToggleAbout};
use crate::atlas::tests::{click, settle};
use crate::rail::Page;
use crate::tabs::TabId;
use crate::tabs::test_shell::{TestShell, open_atlas_test_shell, open_test_shell};

const BACK: &str = "header-back";
const FORWARD: &str = "header-forward";

fn page(shell: &TestShell<'_>) -> Option<Page> {
    shell.app.read_with(shell.cx, |app, _| app.active_page())
}

fn can_go(shell: &TestShell<'_>) -> (bool, bool) {
    shell.app.read_with(shell.cx, |app, _| app.history.can_go())
}

fn press(button: MouseButton, cx: &mut VisualTestContext) {
    let bounds = cx.debug_bounds("header");
    let at = bounds.unwrap_or_default().center();
    cx.simulate_mouse_down(at, button, Modifiers::none());
    settle(cx);
}

#[gpui::test]
fn back_and_forward_go_through_the_pages(cx: &mut TestAppContext) {
    let Some(shell) = open_test_shell("history_pages", (1280., 900.), cx) else {
        return;
    };
    assert_eq!(can_go(&shell), (false, false));
    click(shell.cx, "rail-item-skills");
    click(shell.cx, "rail-item-database");
    click(shell.cx, "database-all-Passives");
    click(shell.cx, "rail-item-build");
    let category = |shell: &TestShell<'_>| {
        shell.app.read_with(shell.cx, |app, cx| {
            let page = app.database_page()?.read(cx);
            Some(page.selected_id()?.category)
        })
    };

    click(shell.cx, BACK);
    assert_eq!(page(&shell), Some(Page::Database));
    let passives = category(&shell);
    assert!(passives.is_some());
    // The search of the page has the focus, and the keys still work.
    let (back, forward) = if cfg!(target_os = "macos") {
        ("cmd-[", "cmd-]")
    } else {
        ("alt-left", "alt-right")
    };
    shell.cx.simulate_keystrokes(back);
    settle(shell.cx);
    assert_eq!(page(&shell), Some(Page::Database));
    assert_eq!(category(&shell), None, "the overview shows");
    press(MouseButton::Navigate(NavigationDirection::Back), shell.cx);
    assert_eq!(page(&shell), Some(Page::Tab(TabId::Skills)));
    click(shell.cx, BACK);
    assert_eq!(page(&shell), Some(Page::Tab(TabId::Tree)));
    assert_eq!(can_go(&shell), (false, true));

    click(shell.cx, FORWARD);
    assert_eq!(page(&shell), Some(Page::Tab(TabId::Skills)));
    shell.cx.simulate_keystrokes(forward);
    settle(shell.cx);
    press(
        MouseButton::Navigate(NavigationDirection::Forward),
        shell.cx,
    );
    assert_eq!(category(&shell), passives);

    // A new page takes the place of the pages after this one.
    click(shell.cx, BACK);
    assert_eq!(can_go(&shell), (true, true));
    click(shell.cx, "database-all-Gems");
    assert_eq!(can_go(&shell), (true, false));
}

#[gpui::test]
fn a_page_that_opens_again_is_one_place(cx: &mut TestAppContext) {
    let Some(shell) = open_test_shell("history_same", (1280., 900.), cx) else {
        return;
    };
    click(shell.cx, "rail-item-tree");
    assert_eq!(can_go(&shell), (false, false));
    click(shell.cx, "rail-item-database");
    click(shell.cx, "rail-item-database");
    click(shell.cx, BACK);
    assert_eq!(page(&shell), Some(Page::Tab(TabId::Tree)));
}

#[gpui::test]
fn back_returns_to_the_atlas_tree_and_its_home_page(cx: &mut TestAppContext) {
    let Some(shell) = open_atlas_test_shell("history_atlas", (1280., 900.), cx) else {
        return;
    };
    let is_home = |shell: &TestShell<'_>| {
        shell
            .app
            .read_with(shell.cx, |app, _| app.atlas_home().is_some())
    };
    click(shell.cx, "rail-item-atlas");
    click(shell.cx, "rail-item-atlas");
    assert!(is_home(&shell));
    click(shell.cx, BACK);
    assert_eq!(page(&shell), Some(Page::Atlas));
    assert!(!is_home(&shell));
    click(shell.cx, BACK);
    assert_eq!(page(&shell), Some(Page::Tab(TabId::Tree)));
    click(shell.cx, FORWARD);
    click(shell.cx, FORWARD);
    assert!(is_home(&shell));
}

#[gpui::test]
fn another_build_or_game_starts_a_new_history(cx: &mut TestAppContext) {
    let Some(shell) = open_test_shell("history_build", (1280., 900.), cx) else {
        return;
    };
    click(shell.cx, "rail-item-skills");
    assert_eq!(can_go(&shell), (true, false));
    shell
        .session
        .update(shell.cx, |session, cx| session.new_build(Game::Poe1, cx));
    settle(shell.cx);
    assert_eq!(can_go(&shell), (false, false));

    click(shell.cx, "rail-item-skills");
    assert_eq!(can_go(&shell), (true, false));
    shell.app.update(shell.cx, |app, cx| {
        app.request_switch_game(Game::Poe2, cx);
    });
    settle(shell.cx);
    assert_eq!(can_go(&shell), (false, false));
}

#[gpui::test]
fn a_dialog_keeps_its_page_and_an_edit_starts_no_place(cx: &mut TestAppContext) {
    let Some(shell) = open_test_shell("history_dialog", (1280., 900.), cx) else {
        return;
    };
    click(shell.cx, "rail-item-skills");
    shell.session.update(shell.cx, |session, cx| {
        session.set_build_header(Some(42), None, cx);
    });
    shell.cx.dispatch_action(ToggleAbout);
    settle(shell.cx);
    assert!(shell.app.read_with(shell.cx, DesktopApp::has_open_modal));
    shell.cx.dispatch_action(GoBack);
    settle(shell.cx);
    assert_eq!(page(&shell), Some(Page::Tab(TabId::Skills)));
    shell.cx.dispatch_action(ToggleAbout);
    shell.cx.dispatch_action(GoBack);
    settle(shell.cx);
    assert_eq!(page(&shell), Some(Page::Tab(TabId::Tree)));
    let level = shell.session.read_with(shell.cx, |session, _| {
        session.build().map(|build| build.level)
    });
    assert_eq!(level, Some(42), "Back undoes no edit");
}
