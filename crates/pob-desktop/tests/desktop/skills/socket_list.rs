//! The Socket Groups list: keyboard scrolling and opening the selected group's menu from the
//! keyboard (`Shift+F10` and the Menu key).

use gpui::{Modifiers, TestAppContext};
use pob_desktop::TabId;

use super::open_skills_tab;
use crate::support::scroll::assert_keys_scroll_to;

#[gpui::test]
fn end_scrolls_the_last_socket_group_into_view(cx: &mut TestAppContext) {
    let Some((_fixture, app, session, visual)) = open_skills_tab("skills_list_scroll", cx) else {
        return;
    };
    session.update(visual, |session, cx| {
        for index in 0..25 {
            session.run_edit(
                move |session| session.add_skill_group(Some(format!("Group {index}")), None),
                cx,
            );
        }
    });
    visual.run_until_parked();
    app.update(visual, |app, cx| app.select_tab(TabId::Skills, cx));
    visual.run_until_parked();
    let groups = session.read_with(visual, |s, _| s.build().map_or(0, |b| b.skills.len()));
    assert_eq!(groups, 25);
    let list = visual.debug_bounds("socket-group-list").unwrap_or_default();
    let window = visual.update(|window, _| window.viewport_size().height);
    assert!(
        list.size.height > gpui::px(0.) && list.bottom() < window,
        "the list {list:?} scrolls inside the window of {window:?}"
    );
    assert_keys_scroll_to(
        visual,
        ("socket-group-row-0", "socket-group-row-24"),
        "end",
        1,
        f32::from(list.size.height),
    );
}

#[gpui::test]
fn shift_f10_and_menu_key_open_the_selected_socket_group_menu_at_its_row(cx: &mut TestAppContext) {
    let Some((_fixture, app, session, visual)) = open_skills_tab("skills_list_key_menu", cx) else {
        return;
    };
    session.update(visual, |session, cx| {
        session.run_edit(
            |session| session.add_skill_group(Some("First".to_owned()), None),
            cx,
        );
        session.run_edit(
            |session| session.add_skill_group(Some("Second".to_owned()), None),
            cx,
        );
    });
    visual.run_until_parked();
    app.update(visual, |app, cx| app.select_tab(TabId::Skills, cx));
    visual.run_until_parked();
    let _ = visual.refresh();

    let first = visual.debug_bounds("socket-group-row-0");
    let second = visual.debug_bounds("socket-group-row-1");
    assert!(
        first.is_some() && second.is_some(),
        "both socket group rows paint"
    );
    let (Some(first), Some(second)) = (first, second) else {
        return;
    };

    // Click row 0 to focus the list, then move to row 1 with Down.
    visual.simulate_click(first.center(), Modifiers::none());
    visual.simulate_keystrokes("down");
    visual.run_until_parked();
    let _ = visual.refresh();

    // Shift+F10 opens row 1's menu anchored to row 1's bounds; Enter runs "Set as main skill".
    visual.simulate_keystrokes("shift-f10");
    visual.run_until_parked();
    let _ = visual.refresh();
    let popup = visual.debug_bounds("menu-popup");
    assert!(popup.is_some(), "Shift+F10 opens the socket group menu");
    if let Some(popup) = popup {
        assert!(
            popup.origin.y >= second.top(),
            "menu opens at the selected row (popup={:?}, row0={:?}, row1={:?})",
            popup.origin,
            first,
            second,
        );
    }
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    let main = session.read_with(visual, |s, _| s.build().map(|b| b.main_socket_group));
    assert_eq!(main, Some(2), "Shift+F10 Enter sets group 2 as main skill");

    // Focus returns to the list; Menu key + Down + Enter toggles "Enabled" on group 2.
    visual.simulate_keystrokes("menu down enter");
    visual.run_until_parked();
    let enabled = session.read_with(visual, |s, _| {
        s.build().and_then(|b| b.skills.get(1).map(|g| g.enabled))
    });
    assert_eq!(enabled, Some(false), "Menu key toggles Enabled on group 2");
}
