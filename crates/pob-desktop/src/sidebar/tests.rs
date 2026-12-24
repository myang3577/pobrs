//! The stat breakdowns of the sidebar and keyboard access to it: the focus of a stat row shows its
//! breakdown, Enter and Space pin it, a click while one is pinned unpins it, a scroll or another
//! window closes the hover breakdown. The list shows the changes since the pin until the user pins
//! the stats again, and the line under it opens what the user has to fix.

use gpui::{
    Entity, KeyUpEvent, Keystroke, Modifiers, MouseButton, Pixels, Point, ScrollDelta, ScrollEvent,
    TestAppContext, VisualTestContext, Window, point, px,
};

use super::SidebarPanel;
use crate::actions::PinStats;
use crate::header::game_metadata::GAMES;
use crate::session::SessionController;
use crate::tabs::TabId;
use crate::tabs::test_shell::{TestShell, open_test_shell};

/// Presses and lets go of `key`, as a keyboard click needs.
fn press(key: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(key);
    cx.simulate_event(KeyUpEvent {
        keystroke: Keystroke {
            key: key.to_owned(),
            key_char: None,
            modifiers: Modifiers::default(),
        },
    });
    settle(cx);
}

/// Draws the window again after the focus changed, so that the focus listeners run.
fn settle(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

/// The breakdown keys of the player stat rows of the build of `shell`. The test build has one.
fn stat_keys(shell: &mut TestShell<'_>) -> Vec<String> {
    shell.session.read_with(shell.cx, |session, _| {
        session.build().map_or_default(|build| {
            build
                .sidebar
                .player
                .iter()
                .flatten()
                .filter_map(|row| row.breakdown.clone())
                .collect()
        })
    })
}

/// The hovered and the pinned breakdown keys.
fn breakdown_keys(
    sidebar: &Entity<SidebarPanel>,
    cx: &mut VisualTestContext,
) -> (Option<String>, Option<String>) {
    sidebar.read_with(cx, |sidebar, _| {
        (
            sidebar.breakdown.hovered_key().map(str::to_owned),
            sidebar.pinned_breakdown_key().map(str::to_owned),
        )
    })
}

/// The center of the stat row of `key`.
fn row_center(key: &str, cx: &mut VisualTestContext) -> Point<Pixels> {
    let selector: &'static str = Box::leak(format!("sidebar-stat-{key}").into_boxed_str());
    let bounds = cx.debug_bounds(selector);
    assert!(bounds.is_some(), "{selector} is painted");
    bounds.unwrap_or_default().center()
}

fn has_changes(sidebar: &Entity<SidebarPanel>, cx: &VisualTestContext) -> bool {
    sidebar.read_with(cx, SidebarPanel::has_stat_changes)
}

fn set_level(session: &Entity<SessionController>, level: u32, cx: &mut VisualTestContext) {
    session.update(cx, |session, cx| {
        session.set_build_header(Some(level), None, cx);
    });
    settle(cx);
}

/// The shell and its sidebar, with the key of the first stat row with a breakdown.
fn open_sidebar<'a>(
    name: &str,
    cx: &'a mut TestAppContext,
) -> Option<(TestShell<'a>, Entity<SidebarPanel>, String)> {
    let mut shell = open_test_shell(name, (1512., 827.), cx)?;
    settle(shell.cx);
    let key = stat_keys(&mut shell).into_iter().next();
    assert!(key.is_some(), "a stat row has a breakdown");
    let sidebar = shell
        .app
        .read_with(shell.cx, |app, _| app.sidebar().clone());
    Some((shell, sidebar, key?))
}

#[gpui::test]
fn the_focus_of_a_stat_row_shows_its_breakdown_and_enter_or_space_pins_it(cx: &mut TestAppContext) {
    let Some((shell, sidebar, key)) = open_sidebar("sidebar_stat_keys", cx) else {
        return;
    };
    let handle = sidebar.read_with(shell.cx, |sidebar, _| {
        sidebar.stat_focus.handle(|row| *row == key)
    });
    assert!(handle.is_some(), "the row takes the focus");
    let Some(handle) = handle else {
        return;
    };

    shell.cx.update(|window, cx| window.focus(&handle, cx));
    settle(shell.cx);
    assert_eq!(
        breakdown_keys(&sidebar, shell.cx).0,
        Some(key.clone()),
        "the focus shows it"
    );

    press("enter", shell.cx);
    assert_eq!(
        breakdown_keys(&sidebar, shell.cx).1,
        Some(key),
        "Enter pins it"
    );
    press("space", shell.cx);
    assert_eq!(
        breakdown_keys(&sidebar, shell.cx).1,
        None,
        "Space unpins it"
    );

    shell.cx.update(Window::blur);
    settle(shell.cx);
    assert_eq!(breakdown_keys(&sidebar, shell.cx).0, None);
}

/// The menu of a stat row pins its breakdown and copies its value.
#[gpui::test]
fn the_menu_of_a_stat_row_shows_its_breakdown_and_copies_its_value(cx: &mut TestAppContext) {
    let Some((shell, sidebar, key)) = open_sidebar("sidebar_stat_menu", cx) else {
        return;
    };
    let at = row_center(&key, shell.cx);
    let right_click = |keys: &str, cx: &mut VisualTestContext| {
        cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
        cx.simulate_keystrokes(keys);
        settle(cx);
    };
    right_click("down down enter", shell.cx);
    assert_eq!(breakdown_keys(&sidebar, shell.cx).1, Some(key.clone()));
    right_click("down down enter", shell.cx);
    assert_eq!(
        breakdown_keys(&sidebar, shell.cx).1,
        Some(key.clone()),
        "Show breakdown keeps it pinned"
    );

    right_click("down down down enter", shell.cx);
    let value = shell.session.read_with(shell.cx, |session, _| {
        let rows = session.build().map(|build| build.sidebar.player.clone());
        rows.into_iter()
            .flatten()
            .flatten()
            .find(|row| row.breakdown.as_deref() == Some(key.as_str()))
            .map(|row| row.text)
    });
    let copied = shell.cx.read_from_clipboard().and_then(|item| item.text());
    assert!(value.is_some());
    assert_eq!(copied, value);
}

/// A click with the platform modifier and the menu of a stat row open the Calcs page.
#[gpui::test]
fn a_stat_row_opens_the_calcs_page(cx: &mut TestAppContext) {
    let Some((shell, sidebar, key)) = open_sidebar("sidebar_stat_calcs", cx) else {
        return;
    };
    let at = row_center(&key, shell.cx);
    let page = |cx: &VisualTestContext| shell.app.read_with(cx, |app, _| app.active_tab());
    assert_ne!(page(shell.cx), Some(TabId::Calcs));
    let modifiers = shell.cx.update(|_, cx| Modifiers::secondary_key(cx));
    shell.cx.simulate_click(at, modifiers);
    settle(shell.cx);
    assert_eq!(page(shell.cx), Some(TabId::Calcs));
    assert_eq!(
        breakdown_keys(&sidebar, shell.cx).1,
        None,
        "it does not pin"
    );

    shell
        .app
        .update(shell.cx, |app, cx| app.select_tab(TabId::Tree, cx));
    settle(shell.cx);
    shell
        .cx
        .simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    shell.cx.simulate_keystrokes("down enter");
    settle(shell.cx);
    assert_eq!(page(shell.cx), Some(TabId::Calcs));
}

/// As in upstream, a click while a breakdown is pinned only unpins it.
#[gpui::test]
fn a_second_click_on_the_pinned_row_unpins_it(cx: &mut TestAppContext) {
    let Some((shell, sidebar, key)) = open_sidebar("sidebar_stat_unpin", cx) else {
        return;
    };
    let at = row_center(&key, shell.cx);
    let click = |cx: &mut VisualTestContext| {
        cx.simulate_click(at, Modifiers::default());
        settle(cx);
        breakdown_keys(&sidebar, cx).1
    };
    assert_eq!(click(shell.cx), Some(key.clone()));
    assert_eq!(click(shell.cx), None, "a second click unpins");
    assert_eq!(click(shell.cx), Some(key), "a third click pins again");
}

#[gpui::test]
fn a_scroll_or_another_window_closes_the_hover_breakdown(cx: &mut TestAppContext) {
    let Some((shell, sidebar, key)) = open_sidebar("sidebar_stat_hover_end", cx) else {
        return;
    };
    let at = row_center(&key, shell.cx);
    // From another part of the window, so that the row sees the pointer enter.
    let hover = |cx: &mut VisualTestContext| {
        cx.simulate_mouse_move(point(px(1400.), px(800.)), None, Modifiers::default());
        cx.simulate_mouse_move(at, None, Modifiers::default());
        settle(cx);
        breakdown_keys(&sidebar, cx).0
    };
    assert_eq!(hover(shell.cx), Some(key.clone()));
    shell.cx.simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Pixels(point(px(0.), px(-10.))),
        ..ScrollEvent::default()
    });
    settle(shell.cx);
    assert_eq!(
        breakdown_keys(&sidebar, shell.cx).0,
        None,
        "a scroll closes it"
    );

    assert_eq!(hover(shell.cx), Some(key));
    shell.cx.deactivate_window();
    settle(shell.cx);
    assert_eq!(
        breakdown_keys(&sidebar, shell.cx).0,
        None,
        "another window closes it"
    );
}

/// The line under the stats opens the list of problems, and a fix goes to its page and closes the
/// list.
#[gpui::test]
fn the_list_of_problems_leads_to_their_pages(cx: &mut TestAppContext) {
    let Some((shell, _, _)) = open_sidebar("sidebar_problems", cx) else {
        return;
    };
    let app = shell.app.clone();
    set_level(&shell.session, 60, shell.cx);
    let click = |selector: &'static str, cx: &mut VisualTestContext| {
        let bounds = cx.debug_bounds(selector);
        assert!(bounds.is_some(), "{selector} shows");
        let center = bounds.unwrap_or_default().center();
        cx.simulate_click(center, Modifiers::default());
        settle(cx);
    };
    app.update(shell.cx, |app, cx| app.select_tab(TabId::Notes, cx));
    settle(shell.cx);
    assert!(shell.cx.debug_bounds("sidebar-problem-list").is_none());
    click("sidebar-problems", shell.cx);
    assert!(shell.cx.debug_bounds("sidebar-problem-0").is_some());

    press("escape", shell.cx);
    assert!(shell.cx.debug_bounds("sidebar-problem-list").is_none());

    click("sidebar-problems", shell.cx);
    click("sidebar-fix-0", shell.cx);
    assert!(shell.cx.debug_bounds("sidebar-problem-list").is_none());
    assert_eq!(
        app.read_with(shell.cx, |app, _| app.active_tab()),
        Some(TabId::Items),
        "the resistances are below the cap"
    );
}

/// The open list does not follow the user to another page.
#[gpui::test]
fn a_page_key_closes_the_list_of_problems(cx: &mut TestAppContext) {
    let Some((shell, _, _)) = open_sidebar("sidebar_problems_page", cx) else {
        return;
    };
    set_level(&shell.session, 60, shell.cx);
    let bounds = shell.cx.debug_bounds("sidebar-problems");
    assert!(bounds.is_some(), "the build has problems");
    let center = bounds.unwrap_or_default().center();
    shell.cx.simulate_click(center, Modifiers::default());
    settle(shell.cx);
    assert!(shell.cx.debug_bounds("sidebar-problem-list").is_some());

    press("secondary-2", shell.cx);
    assert!(shell.cx.debug_bounds("sidebar-problem-list").is_none());
}

#[gpui::test]
fn page_keys_scroll_the_focused_stat_list(cx: &mut TestAppContext) {
    let Some(shell) = open_test_shell("sidebar_stat_page_keys", (1512., 160.), cx) else {
        return;
    };
    let sidebar = shell
        .app
        .read_with(shell.cx, |app, _| app.sidebar().clone());
    let (focus, scroll) = sidebar.read_with(shell.cx, |sidebar, _| {
        (
            sidebar.stats_pane_focus.clone(),
            sidebar.stats_scroll.clone(),
        )
    });
    settle(shell.cx);
    assert!(scroll.max_offset().y > px(0.), "the stat list overflows");
    shell.cx.update(|window, cx| window.focus(&focus, cx));
    settle(shell.cx);

    press("pagedown", shell.cx);
    let page = -scroll.offset().y;
    assert!(page < scroll.max_offset().y, "the list has a second page");
    assert!(page > px(0.), "Page Down scrolls the list");
    press("space", shell.cx);
    assert!(-scroll.offset().y > page, "Space scrolls the focused list");
    press("home", shell.cx);
    assert_eq!(scroll.offset().y, px(0.));
}

#[gpui::test]
fn the_list_shows_the_changes_since_the_pin(cx: &mut TestAppContext) {
    let Some((shell, sidebar, _)) = open_sidebar("sidebar_pin", cx) else {
        return;
    };
    assert!(!has_changes(&sidebar, shell.cx), "a build opens pinned");
    assert!(
        shell.cx.debug_bounds("sidebar-pin").is_none(),
        "nothing changed"
    );

    set_level(&shell.session, 60, shell.cx);
    assert!(has_changes(&sidebar, shell.cx));

    let pin = shell.cx.debug_bounds("sidebar-pin");
    assert!(pin.is_some(), "the pin button shows");
    let center = pin.unwrap_or_default().center();
    shell.cx.simulate_click(center, Modifiers::default());
    settle(shell.cx);
    assert!(
        !has_changes(&sidebar, shell.cx),
        "a click pins the stats again"
    );

    shell.session.update(shell.cx, SessionController::undo);
    settle(shell.cx);
    assert!(has_changes(&sidebar, shell.cx), "an undo is a change too");
    shell.cx.dispatch_action(PinStats);
    settle(shell.cx);
    assert!(!has_changes(&sidebar, shell.cx));
}

/// The build has no minion now, but it had one at the pin.
#[gpui::test]
fn the_stats_of_a_lost_minion_stay_in_the_list(cx: &mut TestAppContext) {
    let Some((shell, sidebar, _)) = open_sidebar("sidebar_lost_minion", cx) else {
        return;
    };
    assert!(shell.cx.debug_bounds("sidebar-lost-MinionLife").is_none());
    sidebar.update(shell.cx, |sidebar, cx| {
        let baseline = sidebar.baseline.as_mut();
        let row = baseline.as_ref().and_then(|baseline| {
            let row = baseline.sidebar.player.iter().flatten().next();
            row.cloned()
        });
        assert!(row.is_some(), "the build has a stat");
        if let (Some(baseline), Some(mut row)) = (baseline, row) {
            "MinionLife".clone_into(&mut row.key);
            baseline.stats.insert(row.key.clone(), 500.);
            baseline.sidebar.minion = Some(vec![vec![row]]);
        }
        cx.notify();
    });
    settle(shell.cx);
    assert!(sidebar.read_with(shell.cx, SidebarPanel::has_stat_changes));
    assert!(shell.cx.debug_bounds("sidebar-lost-MinionLife").is_some());
}

/// Each game keeps its open build, so a game switch also keeps the pin of its stats.
#[gpui::test]
fn each_game_keeps_its_pin(cx: &mut TestAppContext) {
    let Some((shell, sidebar, _)) = open_sidebar("sidebar_pin_games", cx) else {
        return;
    };
    set_level(&shell.session, 60, shell.cx);
    assert!(has_changes(&sidebar, shell.cx));

    let game = shell
        .session
        .read_with(shell.cx, |session, _| session.active_game());
    let other = GAMES.into_iter().find(|&other| other != game);
    assert!(other.is_some());
    for next in [other, Some(game)].into_iter().flatten() {
        shell
            .app
            .update(shell.cx, |app, cx| app.request_switch_game(next, cx));
        settle(shell.cx);
        assert_eq!(has_changes(&sidebar, shell.cx), next == game, "{next}");
    }
}
