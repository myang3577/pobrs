//! The header controls: Tab reaches the game switcher, Enter switches the game, and the step
//! buttons of Level change the level.

use gpui::{Modifiers, TestAppContext};
use pob_core::Game;

use super::{open_shell, write_both_games};
use crate::support::app::new_fixture;
use crate::support::keys::press;

#[gpui::test]
fn enter_on_the_focused_game_switches_the_game(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("header_game_keys") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (_, session, visual) = open_shell(&fixture, data_dir, cx);
    let poe1 = visual.debug_bounds("game-poe1");
    assert!(poe1.is_some(), "the game switcher shows");
    visual.simulate_click(poe1.unwrap_or_default().center(), Modifiers::default());
    press(visual, "tab");
    press(visual, "enter");
    assert_eq!(
        session.read_with(visual, |session, _| session.active_game()),
        Game::Poe2
    );
}

#[gpui::test]
fn the_step_buttons_of_level_change_the_level(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("header_level_steps") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (_, session, visual) = open_shell(&fixture, data_dir, cx);
    let level = |visual: &mut gpui::VisualTestContext| {
        session.read_with(visual, |session, _| {
            session.build().map(|build| build.level)
        })
    };
    let start = level(visual);
    let plus = visual.debug_bounds("increase");
    assert!(plus.is_some(), "the + button of Level shows");
    visual.simulate_click(plus.unwrap_or_default().center(), Modifiers::default());
    visual.run_until_parked();
    assert_eq!(level(visual), start.map(|level| level + 1));
}
