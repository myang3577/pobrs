//! Interaction tests of the Skills tab through the desktop shell: background task cancellation
//! and the tooltips of the buttons.

mod tooltips;

use gpui::{AppContext, Modifiers, MouseButton, TestAppContext, VisualTestContext};
use pob_core::Game;
use pob_session::{SessionKind, Sessions};

use crate::actions::{self, SelectTab2};
use crate::tabs::test_support::new_fixture;
use crate::{DesktopApp, SessionController, register_quit_handler};

fn press_selector(selector: &'static str, visual: &mut VisualTestContext) {
    let _ = visual.refresh();
    let bounds = visual.debug_bounds(selector);
    assert!(bounds.is_some(), "expected `{selector}` to be painted");
    if let Some(bounds) = bounds {
        let center = bounds.center();
        visual.simulate_mouse_down(center, MouseButton::Left, Modifiers::none());
        visual.simulate_mouse_up(center, MouseButton::Left, Modifiers::none());
    }
}

#[gpui::test]
fn closing_gem_picker_and_switching_groups_cancel_running_ranking(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("skills_cancel_ranking") else {
        return;
    };
    let data_dir = fixture.root().join("data");
    assert!(fixture.write_game_data(Game::Poe1, "data").is_ok());
    assert!(fixture.write_game_data(Game::Poe2, "data").is_ok());

    assert!(cx.update(rubigo::init).is_ok());
    cx.update(actions::bind_keys);
    cx.update(register_quit_handler);
    let session = cx.new(|cx| {
        let sessions = Sessions::new(
            fixture.root().join("builds"),
            fixture.root().join("settings.json"),
        );
        let (_, session) = sessions.open(SessionKind::Window);
        SessionController::new(sessions, session, Ok(data_dir), cx)
    });
    let app_session = session.clone();
    let (app, visual) = cx.add_window_view(move |window, cx| {
        window.activate_window();
        DesktopApp::new(app_session, window, cx)
    });
    visual.run_until_parked();
    visual.dispatch_action(SelectTab2);
    visual.run_until_parked();

    // Create two socket groups so we can cancel via Escape and via switching groups.
    for _ in 0..2 {
        press_selector("skills-new-btn", visual);
        visual.run_until_parked();
        let _ = visual.refresh();
        visual.run_until_parked();
        visual.simulate_keystrokes("escape");
        visual.run_until_parked();
    }

    // Select Group 0 and open slot 0 without draining background ranking work.
    press_selector("socket-group-row-0", visual);
    visual.run_until_parked();
    press_selector("gem-select-slot-0", visual);

    let token_on_open = app.read_with(visual, |a, cx| {
        a.skills_tab().read(cx).running_ranking_cancel_token(0, cx)
    });
    assert!(token_on_open.is_some(), "expected running gem ranking task");
    let Some(token_on_open) = token_on_open else {
        return;
    };
    assert!(!token_on_open.is_canceled());

    // Pressing Escape closes the picker and cancels its CancelToken.
    visual.simulate_keystrokes("escape");
    assert!(token_on_open.is_canceled());
    assert!(
        app.read_with(visual, |a, cx| {
            a.skills_tab().read(cx).running_ranking_cancel_token(0, cx)
        })
        .is_none()
    );

    // Reopen slot 0, then switch to Group 1; switching groups cancels the running task too.
    press_selector("gem-select-slot-0", visual);
    let token_on_reopen = app.read_with(visual, |a, cx| {
        a.skills_tab().read(cx).running_ranking_cancel_token(0, cx)
    });
    assert!(token_on_reopen.is_some(), "expected running task on reopen");
    let Some(token_on_reopen) = token_on_reopen else {
        return;
    };
    assert!(!token_on_reopen.is_canceled());

    press_selector("socket-group-row-1", visual);
    let _ = visual.refresh();
    assert!(token_on_reopen.is_canceled());
}
