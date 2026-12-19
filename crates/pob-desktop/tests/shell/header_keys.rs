//! The keyboard in the header: Tab reaches the game switcher, and Enter switches the game.

use gpui::{Modifiers, TestAppContext};
use pob_core::Game;

use crate::keys::press;
use crate::support::new_fixture;
use crate::{open_shell, write_both_games};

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
