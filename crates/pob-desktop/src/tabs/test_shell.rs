//! The shell of the colocated interaction tests of the tabs: game data of both games and a new
//! `PoE` 1 build.

use std::time::Duration;

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
use pob_core::Game;
use pob_fixtures::DesktopFixture;

use super::test_support::{new_fixture, open_shell, write_both_games};
use crate::{DesktopApp, SessionController};

/// An open shell of the size `width` × `height`, with its fixture.
pub(crate) struct TestShell<'a> {
    pub(crate) fixture: DesktopFixture,
    pub(crate) app: Entity<DesktopApp>,
    pub(crate) session: Entity<SessionController>,
    pub(crate) cx: &'a mut VisualTestContext,
}

/// Opens the shell with game data of both games and a new `PoE` 1 build.
pub(crate) fn open_test_shell<'a>(
    name: &str,
    (width, height): (f32, f32),
    cx: &'a mut TestAppContext,
) -> Option<TestShell<'a>> {
    let fixture = new_fixture(name)?;
    let (app, session, cx) = open_shell(&fixture, write_both_games(&fixture), cx);
    cx.simulate_resize(size(px(width), px(height)));
    session.update(cx, |session, cx| session.new_build(Game::Poe1, cx));
    cx.run_until_parked();
    Some(TestShell {
        fixture,
        app,
        session,
        cx,
    })
}

impl TestShell<'_> {
    /// Rests the pointer on the element `selector` until its tooltip can show.
    pub(crate) fn rest_on(&mut self, selector: &'static str) {
        let bounds = self.cx.debug_bounds(selector);
        assert!(bounds.is_some(), "{selector} shows");
        if let Some(bounds) = bounds {
            self.cx
                .simulate_mouse_move(bounds.center(), None, Modifiers::none());
        }
        self.cx.executor().advance_clock(Duration::from_secs(1));
        self.cx.run_until_parked();
    }

    /// Presses and releases `key`, as a real key press does.
    pub(crate) fn press(&mut self, key: &'static str) {
        super::test_keys::press(self.cx, key);
    }
}
