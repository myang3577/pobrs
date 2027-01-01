//! Tests for the page on which the app opens over the game.

use gpui::TestAppContext;
use pob_core::Game;

use super::{in_game, open};
use crate::rail::Page;

#[gpui::test]
fn the_app_opens_on_the_settings_and_then_as_the_user_left_it(cx: &mut TestAppContext) {
    let Some((overlay, mut window)) = in_game("overlay_app_again", cx) else {
        return;
    };
    let mut app = open(&overlay, cx);
    assert_eq!(app.page(), Some(Page::Overlay));
    app.show(Page::Database);
    app.cx.simulate_keystrokes("shift-space");
    window.make_dirty("A change in the window");

    let app_again = open(&overlay, cx);
    assert_eq!(app_again.window, app.window);
    assert_eq!(app_again.page(), Some(Page::Database));
    assert!(
        app.session
            .read_with(&app.cx, |session, _| session.is_dirty())
    );
}

#[gpui::test]
fn the_first_page_shows_also_in_the_game_without_the_open_build(cx: &mut TestAppContext) {
    let Some((overlay, _window)) = in_game("overlay_app_first_page", cx) else {
        return;
    };
    overlay.focus(Some(Game::Poe2), cx);
    let app = open(&overlay, cx);
    assert_eq!(app.page(), Some(Page::Overlay));
}
