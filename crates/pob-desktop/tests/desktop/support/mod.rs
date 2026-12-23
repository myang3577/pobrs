//! Helpers shared by the `pob-desktop` interaction tests.

pub(crate) mod app;
pub(crate) mod keys;
pub(crate) mod menu;
pub(crate) mod scroll;
pub(crate) mod text;
pub(crate) mod windows;

use std::rc::Rc;

use gpui::{Empty, TestAppContext};

/// The apps of the tests must not stay in memory: the raster tiles of all of them need tens of GB.
#[test]
fn the_app_of_a_test_is_freed() {
    let mut first = TestAppContext::single();
    first.add_window_view(|_, _| Empty);
    app::free_after_test(&first);
    let first_app = Rc::downgrade(&first.app);
    drop(first);
    assert!(first_app.upgrade().is_some(), "GPUI keeps the app");

    app::free_after_test(&TestAppContext::single());
    assert!(first_app.upgrade().is_none());
}
