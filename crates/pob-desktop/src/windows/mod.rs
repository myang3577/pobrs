//! The windows of the process. Each window has its own session, and all sessions share the build
//! library, the settings, and the game data. [`crash`] shows the errors of the process in the
//! windows.

mod agents;
mod changes;
pub mod crash;
pub mod menus;
mod motion;
#[cfg(target_os = "macos")]
pub(crate) mod native_tabs;
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub mod overlay;
pub(crate) mod prompts;
pub(crate) mod quit;
mod tree_art;
pub mod updates;
pub mod welcome;
pub(crate) mod window_tabs;
pub mod zoom;

pub use agents::{McpEndpointStatus, default_endpoint_url, serve_agents};
pub(crate) use quit::QuitAnswer;
pub use quit::is_quitting;

use std::path::PathBuf;
use std::sync::Arc;

use gpui::{
    App, AppContext, Bounds, Global, Task, TaskExt, TitlebarOptions, WindowBounds, WindowHandle,
    WindowId, WindowOptions, px, size,
};
use pob_core::Game;
use pob_session::poe_ninja::BuildLeagueSource;
use pob_session::settings::LocationFile;
use pob_session::{SessionError, SessionId, SessionKind, Sessions};
use pob_trade::TradeTransport;
use rustc_hash::FxHashMap;

use crate::actions::NewWindow;
use crate::app::DesktopApp;
use crate::dialogs::similar_builds::leagues::PoeNinjaLeagues;
use crate::dialogs::trade::site::TradeSite;
use crate::home::builds::import::opened_link::OpenedLinkQueue;
use crate::rail::ToolId;
use crate::session::{GameDataLoad, ImportRequest, SessionController, StartupBuild};

const WINDOW_WIDTH: f32 = 1440.0;
const WINDOW_HEIGHT: f32 = 900.0;

/// The sessions of the process, the load of their game data, the session of each window, and the
/// location file of the user folder.
struct WindowSessions {
    sessions: Sessions,
    game_data: GameDataLoad,
    windows: FxHashMap<WindowId, SessionId>,
    location: LocationFile,
}

impl Global for WindowSessions {}

/// The ways of the app to the sites that it gets data from. The tests give ways without the
/// network.
pub struct Sites {
    /// The trade site.
    pub trade: Arc<dyn TradeTransport>,
    /// The build leagues of poe.ninja.
    pub build_leagues: Arc<dyn BuildLeagueSource>,
}

/// Sets up the windows of `sessions`, whose game data loads from `data_dir` when the first window
/// opens. `location` records a change of the user folder, and `sites` gets the data of the trade
/// site and poe.ninja. It registers the [`NewWindow`] and [`crate::actions::Quit`] actions, quits
/// the app when the last window of a session closes, and shows the changes of agents in the
/// windows.
pub fn init(
    sessions: Sessions,
    data_dir: Result<PathBuf, SessionError>,
    location: LocationFile,
    sites: Sites,
    cx: &mut App,
) {
    let game_data = GameDataLoad::new(sessions.clone(), data_dir);
    crash::set_logs_dir(sessions.library().user_folder().logs_dir());
    crash::serve(cx);
    changes::show_agent_changes(&sessions, cx);
    tree_art::warm_agent_sessions(&sessions, cx);
    motion::sync_reduce_motion(cx);
    crate::widgets::input::key_repeat::init(cx);
    TradeSite::install(sites.trade, cx);
    PoeNinjaLeagues::install(sites.build_leagues, cx);
    cx.set_global(WindowSessions {
        sessions,
        game_data,
        windows: FxHashMap::default(),
        location,
    });
    zoom::start(cx);
    // The active window is busy until the dispatch of the action ends.
    cx.on_action(|_: &NewWindow, cx| cx.defer(open_new_window));
    quit::register(cx);
    cx.on_window_closed(|cx, window| {
        let state = cx.global_mut::<WindowSessions>();
        // Another window, such as the welcome window, is not the last window of a session.
        let Some(id) = state.windows.remove(&window) else {
            return;
        };
        let _ = state.sessions.close(&id);
        if state.windows.is_empty() {
            quit::commit(cx);
        }
    })
    .detach();
}

/// Opens a window with a new session, whose build is a clean build of `game` or the `startup`
/// build. The sessions know whether the window is active, and the activation of the window applies
/// the reduce motion setting of the system. Closing the window closes the session.
pub fn open_window(
    game: Game,
    startup: StartupBuild,
    cx: &mut App,
) -> Task<gpui::Result<WindowHandle<DesktopApp>>> {
    open_window_with(game, startup, ToolId::Builds, None, cx)
}

fn open_window_with(
    game: Game,
    startup: StartupBuild,
    tool: ToolId,
    initial_import: Option<ImportRequest>,
    cx: &mut App,
) -> Task<gpui::Result<WindowHandle<DesktopApp>>> {
    cx.open_window(window_options(cx), move |window, cx| {
        let state = cx.global_mut::<WindowSessions>();
        let (id, session) = state.sessions.open(SessionKind::Window, game);
        state.windows.insert(window.window_handle().window_id(), id);
        let sessions = state.sessions.clone();
        let game_data = state.game_data.clone();
        let controller = cx.new(|cx| SessionController::new(session, game_data, startup, cx));
        cx.new(|cx| {
            cx.observe_window_activation(window, move |_, window, cx| {
                if window.is_window_active() {
                    sessions.set_window_focused(id);
                    motion::sync_reduce_motion(cx);
                }
            })
            .detach();
            let mut app = DesktopApp::new(controller.clone(), window, cx);
            if tool != ToolId::Builds {
                app.select_tool(tool, window, cx);
            }
            if let Some(request) = initial_import {
                controller.update(cx, |session, cx| {
                    session.import_build(request.code, request.import_link, cx);
                });
            }
            app
        })
    })
}

/// The window that shows a toast of the app: the active window, or else the first window.
pub(crate) fn toast_window(cx: &App) -> Option<WindowId> {
    let windows = cx.windows();
    cx.active_window()
        .into_iter()
        .chain(windows)
        .find(|window| window.downcast::<DesktopApp>().is_some())
        .map(|window| window.window_id())
}

/// The location file of the user folder.
pub(crate) fn user_folder_location(cx: &App) -> LocationFile {
    cx.global::<WindowSessions>().location.clone()
}

/// Makes each window read the user folder and the status of its build again after a change of the
/// user folder, and the menus read its settings.
pub(crate) fn reload_libraries(cx: &mut App) {
    let folder = cx
        .global::<WindowSessions>()
        .sessions
        .library()
        .user_folder();
    crash::set_logs_dir(folder.logs_dir());
    let controllers: Vec<_> = cx
        .windows()
        .into_iter()
        .filter_map(|handle| handle.downcast::<DesktopApp>())
        .filter_map(|handle| handle.read(cx).ok().map(|app| app.session().clone()))
        .collect();
    for controller in controllers {
        controller.update(cx, SessionController::reload_library);
    }
    zoom::apply(cx);
    // The Automatic Updates item shows the setting of the new user folder.
    menus::refresh(cx);
}

fn window_options(cx: &App) -> WindowOptions {
    let bounds = Bounds::centered(None, size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), cx);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("pobrs".into()),
            ..Default::default()
        }),
        #[cfg(target_os = "macos")]
        tabbing_identifier: Some("pobrs".into()),
        ..Default::default()
    }
}

/// Opens a window with a clean build of the game of the active window, or of `PoE` 1 when no
/// window is active.
pub fn open_new_window(cx: &mut App) {
    open_new_window_for_tool(ToolId::Builds, cx);
}

fn active_window_game(cx: &App) -> Game {
    cx.active_window()
        .and_then(|window| window.downcast::<DesktopApp>())
        .and_then(|window| window.read(cx).ok())
        .map_or(Game::Poe1, |app| app.session().read(cx).active_game())
}

/// Opens a new window positioned on `tool`, using the game of the active window (or `PoE` 1).
pub(crate) fn open_new_window_for_tool(tool: ToolId, cx: &mut App) {
    open_window_with(active_window_game(cx), StartupBuild::New, tool, None, cx)
        .detach_and_log_err(cx);
}

/// Opens a new window (or native tab on macOS) with `request` imported into its session, and
/// activates it.
pub(crate) fn open_imported_build(request: ImportRequest, cx: &mut App) {
    let opening = open_window_with(
        active_window_game(cx),
        StartupBuild::New,
        ToolId::Builds,
        Some(request),
        cx,
    );
    cx.spawn(async move |cx| {
        if let Ok(window) = opening.await {
            let _ = window.update(cx, |_, window, _| window.activate_window());
        }
    })
    .detach();
}

/// Opens a new window (or native tab on macOS) on the saved build `path`, and activates it.
pub(crate) fn open_saved_build(path: String, cx: &mut App) {
    let opening = open_window_with(
        active_window_game(cx),
        StartupBuild::New,
        ToolId::Builds,
        None,
        cx,
    );
    cx.spawn(async move |cx| {
        if let Ok(window) = opening.await {
            let _ = window.update(cx, |app, window, cx| {
                app.open_recent_build(path, window, cx);
                window.activate_window();
            });
        }
    })
    .detach();
}

/// The later launches that the instance listener sends to the app.
struct Launches(async_channel::Receiver<Vec<String>>);

impl Global for Launches {}

/// Serves each later launch that `launches` receives with [`open_launch`], until the app starts to
/// quit. Then the channel closes, so the listener refuses later launches.
pub fn serve_launches(launches: async_channel::Receiver<Vec<String>>, cx: &mut App) {
    cx.set_global(Launches(launches.clone()));
    cx.spawn(async move |cx| {
        while let Ok(links) = launches.recv().await {
            cx.update(|cx| open_launch(links, cx));
        }
    })
    .detach();
}

/// Closes the channel of later launches, because the app quits.
fn stop_launches(cx: &App) {
    if let Some(launches) = cx.try_global::<Launches>() {
        launches.0.close();
    }
}

/// Serves a later launch of pobrs. Without `links`, it opens a new window. Otherwise the active
/// window opens the build of the newest link, as for a link that the operating system opens.
fn open_launch(links: Vec<String>, cx: &mut App) {
    if links.is_empty() {
        open_new_window(cx);
        return;
    }
    cx.global::<OpenedLinkQueue>().links.push(links);
    OpenedLinkQueue::notify(cx);
    cx.activate(true);
    // A window takes the links when it is active.
    if cx.active_window().is_none()
        && let Some(window) = cx.windows().into_iter().next()
    {
        let _ = window.update(cx, |_, window, _| window.activate_window());
    }
}
