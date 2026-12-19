//! Keyboard access to the sidebar: the focus of a stat row shows its breakdown, Enter and Space
//! pin it, and the focus of the warnings line shows the warnings.

use gpui::{
    Context, IntoElement, KeyUpEvent, Keystroke, Modifiers, Render, TestAppContext,
    VisualTestContext, Window, div, prelude::*, px,
};

use super::warnings::render_warnings;
use crate::tabs::test_shell::open_test_shell;
use crate::widgets::focus_within::FocusWithin;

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

#[gpui::test]
fn the_focus_of_a_stat_row_shows_its_breakdown_and_enter_or_space_pins_it(cx: &mut TestAppContext) {
    let Some(shell) = open_test_shell("sidebar_stat_keys", (1512., 827.), cx) else {
        return;
    };
    let key = shell.session.read_with(shell.cx, |session, _| {
        session.build().and_then(|build| {
            build
                .sidebar
                .player
                .iter()
                .flatten()
                .find_map(|row| row.breakdown.clone())
        })
    });
    assert!(key.is_some(), "a stat row has a breakdown");
    let Some(key) = key else {
        return;
    };
    let sidebar = shell
        .app
        .read_with(shell.cx, |app, _| app.sidebar().clone());
    let handle = sidebar.read_with(shell.cx, |sidebar, _| {
        sidebar.stat_focus.handle(|row| *row == key)
    });
    assert!(handle.is_some(), "the row takes the focus");
    let Some(handle) = handle else {
        return;
    };
    let hovered = |cx: &mut VisualTestContext| {
        sidebar.read_with(cx, |sidebar, _| {
            sidebar.breakdown.hovered_key().map(str::to_owned)
        })
    };
    let pinned = |cx: &mut VisualTestContext| {
        sidebar.read_with(cx, |sidebar, _| {
            sidebar.pinned_breakdown_key().map(str::to_owned)
        })
    };

    shell.cx.update(|window, cx| window.focus(&handle, cx));
    settle(shell.cx);
    assert_eq!(hovered(shell.cx).as_ref(), Some(&key), "the focus shows it");

    press("enter", shell.cx);
    assert_eq!(pinned(shell.cx).as_ref(), Some(&key), "Enter pins it");
    press("space", shell.cx);
    assert_eq!(pinned(shell.cx), None, "Space unpins it");

    shell.cx.update(Window::blur);
    settle(shell.cx);
    assert_eq!(hovered(shell.cx), None);
}

/// A warnings line, as the sidebar shows it.
struct Warnings {
    open: bool,
    focus: FocusWithin,
}

impl Render for Warnings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let warnings = ["You have too many passive points allocated".to_owned()];
        // Below the pointer, which starts at the top left.
        div().size_full().pt(px(200.)).children(render_warnings(
            &warnings,
            self.open,
            &self.focus.handle,
            cx.listener(|view, hovered, _, cx| {
                view.open = *hovered;
                cx.notify();
            }),
            cx,
        ))
    }
}

#[gpui::test]
fn the_focus_of_the_warnings_line_shows_the_warnings(cx: &mut TestAppContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (view, cx) = cx.add_window_view(|window, cx| Warnings {
        open: false,
        focus: FocusWithin::new(window, cx, |view: &mut Warnings, focused, cx| {
            view.open = focused;
            cx.notify();
        })
        .tab_stop(true),
    });
    cx.update(|window, _| window.activate_window());
    settle(cx);
    assert!(cx.debug_bounds("sidebar-warnings-list").is_none());

    let handle = view.read_with(cx, |view, _| view.focus.handle.clone());
    cx.update(|window, cx| window.focus(&handle, cx));
    settle(cx);
    assert!(cx.debug_bounds("sidebar-warnings-list").is_some());

    cx.update(Window::blur);
    settle(cx);
    assert!(cx.debug_bounds("sidebar-warnings-list").is_none());
}

#[gpui::test]
fn page_keys_scroll_the_focused_stat_list(cx: &mut TestAppContext) {
    let Some(shell) = open_test_shell("sidebar_stat_page_keys", (1512., 300.), cx) else {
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
    assert!(page > px(0.), "Page Down scrolls the list");
    press("space", shell.cx);
    assert!(-scroll.offset().y > page, "Space scrolls the focused list");
    press("home", shell.cx);
    assert_eq!(scroll.offset().y, px(0.));
}
