//! The windows of the process. Each window has its own session, and all sessions share the build
//! library, the settings, and the game data.

mod agents;
pub(crate) mod quit;

pub use agents::serve_agents;
pub(crate) use quit::QuitAnswer;
pub use quit::is_quitting;

use std::path::PathBuf;

use gpui::{
    App, AppContext, Bounds, Global, Task, TaskExt, TitlebarOptions, WindowBounds, WindowHandle,
    WindowId, WindowOptions, px, size,
};
use pob_core::Game;
use pob_session::{SessionError, SessionId, SessionKind, Sessions};
use rustc_hash::FxHashMap;

use crate::actions::NewWindow;
use crate::app::DesktopApp;
use crate::session::{GameDataLoad, SessionController, StartupBuild};
use crate::tabs::import::opened_link::OpenedLinkQueue;

const WINDOW_WIDTH: f32 = 1280.0;
const WINDOW_HEIGHT: f32 = 800.0;

/// The sessions of the process, the load of their game data, and the session of each window.
struct WindowSessions {
    sessions: Sessions,
    game_data: GameDataLoad,
    windows: FxHashMap<WindowId, SessionId>,
}

impl Global for WindowSessions {}

/// Sets up the windows of `sessions`, whose game data loads from `data_dir` when the first window
/// opens. It registers the [`NewWindow`] and [`crate::actions::Quit`] actions, and quits the app
/// when the last window closes.
pub fn init(sessions: Sessions, data_dir: Result<PathBuf, SessionError>, cx: &mut App) {
    let game_data = GameDataLoad::new(sessions.clone(), data_dir);
    cx.set_global(WindowSessions {
        sessions,
        game_data,
        windows: FxHashMap::default(),
    });
    // The active window is busy until the dispatch of the action ends.
    cx.on_action(|_: &NewWindow, cx| cx.defer(open_new_window));
    quit::register(cx);
    cx.on_window_closed(|cx, window| {
        let state = cx.global_mut::<WindowSessions>();
        if let Some(id) = state.windows.remove(&window) {
            let _ = state.sessions.close(&id);
        }
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();
}

/// Opens a window with a new session, whose build is a clean build of `game` or the `startup`
/// build. The sessions know whether the window is active. Closing the window closes the session.
pub fn open_window(
    game: Game,
    startup: StartupBuild,
    cx: &mut App,
) -> Task<gpui::Result<WindowHandle<DesktopApp>>> {
    let bounds = Bounds::centered(None, size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), cx);
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("pobrs".into()),
                ..Default::default()
            }),
            ..Default::default()
        },
        move |window, cx| {
            let state = cx.global_mut::<WindowSessions>();
            let (id, session) = state.sessions.open(SessionKind::Window, game);
            state.windows.insert(window.window_handle().window_id(), id);
            let sessions = state.sessions.clone();
            let game_data = state.game_data.clone();
            let controller = cx.new(|cx| SessionController::new(session, game_data, startup, cx));
            cx.new(|cx| {
                cx.observe_window_activation(window, move |_, window, _| {
                    sessions.set_window_active(id, window.is_window_active());
                })
                .detach();
                DesktopApp::new(controller, window, cx)
            })
        },
    )
}

/// Opens a window with a clean build of the game of the active window, or of `PoE` 1 when no
/// window is active.
pub fn open_new_window(cx: &mut App) {
    let game = cx
        .active_window()
        .and_then(|window| window.downcast::<DesktopApp>())
        .and_then(|window| window.read(cx).ok())
        .map_or(Game::Poe1, |app| app.session().read(cx).active_game());
    open_window(game, StartupBuild::New, cx).detach_and_log_err(cx);
}

/// Serves a later launch of pobrs. Without `links`, it opens a new window. Otherwise the active
/// window asks to import the newest link, as for a link that the operating system opens.
pub fn open_launch(links: Vec<String>, cx: &mut App) {
    if links.is_empty() {
        open_new_window(cx);
        return;
    }
    cx.global::<OpenedLinkQueue>().0.push(links);
    OpenedLinkQueue::notify(cx);
    cx.activate(true);
    // A window takes the links when it is active.
    if cx.active_window().is_none()
        && let Some(window) = cx.windows().into_iter().next()
    {
        let _ = window.update(cx, |_, window, _| window.activate_window());
    }
}
