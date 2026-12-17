//! The shell of the colocated interaction tests of the tabs: game data of both games and a new
//! `PoE` 1 build.

use gpui::{Entity, TestAppContext, VisualTestContext, px, size};
use pob_core::Game;
use pob_fixtures::DesktopFixture;

use super::test_support::{open_shell, write_both_games};
use crate::{DesktopApp, WorkbenchStore};

/// An open shell of the size `width` × `height`, with its fixture.
pub(crate) struct TestShell<'a> {
    pub(crate) fixture: DesktopFixture,
    pub(crate) app: Entity<DesktopApp>,
    pub(crate) store: Entity<WorkbenchStore>,
    pub(crate) cx: &'a mut VisualTestContext,
}

/// Opens the shell with game data of both games and a new `PoE` 1 build.
pub(crate) fn open_test_shell<'a>(
    name: &str,
    (width, height): (f32, f32),
    cx: &'a mut TestAppContext,
) -> Option<TestShell<'a>> {
    let fixture = DesktopFixture::new(name);
    assert!(fixture.is_ok(), "create the {name} build fixture");
    let fixture = fixture.ok()?;
    let (app, store, cx) = open_shell(&fixture, write_both_games(&fixture), cx);
    cx.simulate_resize(size(px(width), px(height)));
    store.update(cx, |store, cx| store.new_build(Game::Poe1, cx));
    cx.run_until_parked();
    Some(TestShell {
        fixture,
        app,
        store,
        cx,
    })
}
