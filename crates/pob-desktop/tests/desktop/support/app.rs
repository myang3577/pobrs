//! Shell setup shared by the `pob-desktop` interaction tests.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{Bounds, Entity, TestAppContext, VisualTestContext};
use pob_core::Game;
use pob_desktop::windows::Sites;
use pob_desktop::{DesktopApp, SessionController, StartupBuild, actions, windows};
use pob_fixtures::DesktopFixture;
use pob_session::Sessions;
use pob_session::database::wiki::{Wiki, WikiSource};
use pob_session::import::TransferError;
use pob_session::poe_ninja::prices::{NinjaAnswer, PoeNinjaPrices, PoeNinjaSource};
use pob_session::poe_ninja::{BuildLeague, BuildLeagueSource, BuildLeaguesError};
use pob_trade::{SystemClock, TradeAnswer, TradeError, TradeRequest, TradeTransport};

/// The trade site of the tests that do not search it: every request fails without the network.
#[derive(Debug, Clone, Copy)]
struct OfflineTrade;

impl TradeTransport for OfflineTrade {
    fn send(&self, _: &TradeRequest) -> Result<TradeAnswer, TradeError> {
        Err(TradeError::Request("the tests have no network".to_owned()))
    }
}

/// The poe.ninja of the tests that do not use it: every fetch fails without the network.
#[derive(Debug, Clone, Copy)]
struct OfflineNinja;

impl BuildLeagueSource for OfflineNinja {
    fn build_leagues(&self, _: Game) -> Result<Vec<BuildLeague>, BuildLeaguesError> {
        Err(TransferError::Timeout.into())
    }
}

impl PoeNinjaSource for OfflineNinja {
    fn get(&self, _: &str, _: Option<&str>) -> Result<NinjaAnswer, TransferError> {
        Err(TransferError::Timeout)
    }
}

/// Quits the app of a test when it drops.
struct QuitOnDrop(TestAppContext);

impl Drop for QuitOnDrop {
    fn drop(&mut self) {
        self.0.quit();
    }
}

thread_local! {
    /// The last app that a test of this thread opened.
    static OPEN_APP: RefCell<Option<QuitOnDrop>> = const { RefCell::new(None) };
}

/// Frees the app of `cx` when the thread of the test ends or opens another app.
///
/// `gpui::test` of GPUI 0.3.0 does not run the hooks that free the contexts of `add_window_view`
/// and `VisualTestContext::into_mut`. They keep the app and its raster tiles, more than 100 MB,
/// until the test process ends.
pub(crate) fn free_after_test(cx: &TestAppContext) {
    OPEN_APP.with_borrow_mut(|open| {
        if !open
            .as_ref()
            .is_some_and(|open| Rc::ptr_eq(&open.0.app, &cx.app))
        {
            *open = Some(QuitOnDrop(cx.clone()));
        }
    });
}

/// Creates the fixture `label`. A failure fails the test: callers return early on `None` only
/// because the lints forbid `expect`.
pub(crate) fn new_fixture(label: &str) -> Option<DesktopFixture> {
    let fixture = DesktopFixture::new(label);
    assert!(
        fixture.is_ok(),
        "create the {label} fixture: {:?}",
        fixture.as_ref().err()
    );
    fixture.ok()
}

pub(crate) fn write_both_games(fixture: &DesktopFixture) -> PathBuf {
    let dir = fixture.root().join("data");
    let poe1 = fixture.write_game_data(Game::Poe1, "data");
    assert!(poe1.is_ok(), "write poe1 fixture data");
    let poe2 = fixture.write_game_data(Game::Poe2, "data");
    assert!(poe2.is_ok(), "write poe2 fixture data");
    dir
}

/// Copies the committed `PoE` 1 (Standard and Ruthless 3.30) and `PoE` 2 (`1_0`) Atlas trees
/// into the game data directory `data_dir` of a fixture.
pub(crate) fn write_atlas_data(data_dir: &std::path::Path) {
    let committed = pob_session::settings::bundled_data::development_data_dir();
    for file in [
        "atlas-poe1-3_30.json",
        "atlas-poe1-3_30_ruthless.json",
        "atlas-poe2-1_0.json",
    ] {
        let copied = std::fs::copy(committed.join(file), data_dir.join(file));
        assert!(copied.is_ok(), "copy {file}: {copied:?}");
    }
}

/// Sets up the app as [`init_app`] does and opens its first window.
pub(crate) fn open_shell<'a>(
    fixture: &DesktopFixture,
    data_dir: PathBuf,
    cx: &'a mut TestAppContext,
) -> (
    Entity<DesktopApp>,
    Entity<SessionController>,
    &'a mut VisualTestContext,
) {
    open_shell_with(fixture, data_dir, offline(), cx)
}

/// The wikis without the network.
struct OfflineWiki;

impl WikiSource for OfflineWiki {
    fn get(&self, _: &str) -> Result<String, TransferError> {
        Err(TransferError::Timeout)
    }
}

/// The sites without the network.
pub(crate) fn offline() -> Sites {
    Sites {
        trade: Arc::new(OfflineTrade),
        build_leagues: Arc::new(OfflineNinja),
        prices: Arc::new(PoeNinjaPrices::new(
            Arc::new(OfflineNinja),
            Arc::new(SystemClock),
            &std::env::temp_dir().join("pobrs-offline"),
        )),
        wiki: Arc::new(Wiki::new(Arc::new(OfflineWiki))),
    }
}

/// [`open_shell`] with `sites` as the sites of the app.
pub(crate) fn open_shell_with<'a>(
    fixture: &DesktopFixture,
    data_dir: PathBuf,
    sites: Sites,
    cx: &'a mut TestAppContext,
) -> (
    Entity<DesktopApp>,
    Entity<SessionController>,
    &'a mut VisualTestContext,
) {
    let _ = init_app(fixture, data_dir, sites, cx);
    open_app_window(Game::Poe1, StartupBuild::LastBuild, cx)
}

/// Sets up the app as `main` does, with the sessions of `fixture`, the game data in `data_dir`,
/// and `sites` as the sites of the app. Returns the sessions of the app.
pub(crate) fn init_app(
    fixture: &DesktopFixture,
    data_dir: PathBuf,
    sites: Sites,
    cx: &mut TestAppContext,
) -> Sessions {
    assert!(cx.update(rubigo::init).is_ok());
    cx.update(actions::bind_keys);
    let sessions = Sessions::new(fixture.root(), pob_session::assets::AssetStore::default());
    let app_sessions = sessions.clone();
    let location = pob_session::settings::LocationFile::new(fixture.root());
    cx.update(|cx| windows::init(app_sessions, Ok(data_dir), location, sites, cx));
    sessions
}

/// Opens a window of the app that [`open_shell`] set up, as New Window does.
pub(crate) fn open_app_window(
    game: Game,
    startup: StartupBuild,
    cx: &mut TestAppContext,
) -> (
    Entity<DesktopApp>,
    Entity<SessionController>,
    &mut VisualTestContext,
) {
    let opening = cx.update(|cx| windows::open_window(game, startup, cx));
    let window = cx.foreground_executor().block_test(opening);
    assert!(
        window.is_ok(),
        "open the window: {:?}",
        window.as_ref().err()
    );
    let window = window.unwrap_or_else(|_| unreachable!("the window opened"));
    let visual = VisualTestContext::from_window(window.into(), cx).into_mut();
    let app = window
        .root(visual)
        .unwrap_or_else(|_| unreachable!("the window is open"));
    let session = app.read_with(visual, |app, _| app.session().clone());
    // The size of a test window that `add_window_view` opens, which the layout tests expect.
    let maximized = visual.update(|_, cx| Bounds::maximized(None, cx));
    visual.simulate_resize(maximized.size);
    visual.update(|window, _| window.activate_window());
    visual.run_until_parked();
    free_after_test(visual);
    (app, session, visual)
}
