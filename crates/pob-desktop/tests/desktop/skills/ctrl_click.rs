//! Ctrl+click on a socket group row as macOS delivers it: the Ctrl key goes down, and the press
//! comes as the Right button without Ctrl. It selects the group as a click does and opens no menu.

use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext};
use pob_desktop::SessionController;

use super::fixture::{click_row, click_selector};
use super::open_skills_tab;

fn enabled(session: &Entity<SessionController>, visual: &VisualTestContext) -> bool {
    session.read_with(visual, |s, _| {
        s.build()
            .and_then(|b| b.skills.first())
            .is_some_and(|g| g.enabled)
    })
}

fn main_group(session: &Entity<SessionController>, visual: &VisualTestContext) -> Option<u32> {
    session.read_with(visual, |s, _| s.build().map(|b| b.main_socket_group))
}

#[gpui::test]
fn macos_ctrl_click_selects_the_group_and_the_menu_sets_the_main_group(cx: &mut TestAppContext) {
    let Some((_fixture, _app, session, visual)) = open_skills_tab("skills_macos_ctrl_click", cx)
    else {
        return;
    };
    click_selector("skills-new-btn", visual);
    click_selector("skills-new-btn", visual);
    let _ = visual.refresh();
    visual.run_until_parked();
    click_row(1, MouseButton::Right, Modifiers::none(), visual);
    visual.simulate_keystrokes("down enter");
    visual.run_until_parked();
    assert_eq!(main_group(&session, visual), Some(2));
    let was_enabled = enabled(&session, visual);

    visual.simulate_modifiers_change(Modifiers::control());
    click_row(0, MouseButton::Right, Modifiers::none(), visual);
    visual.simulate_modifiers_change(Modifiers::none());
    visual.run_until_parked();
    assert_eq!(
        enabled(&session, visual),
        was_enabled,
        "Ctrl+click does not toggle"
    );
    assert_eq!(
        main_group(&session, visual),
        Some(2),
        "Ctrl+click is no right click"
    );

    click_row(0, MouseButton::Right, Modifiers::none(), visual);
    visual.simulate_keystrokes("down enter");
    visual.run_until_parked();
    assert_eq!(
        main_group(&session, visual),
        Some(1),
        "the menu of a right click sets the main group"
    );
}
