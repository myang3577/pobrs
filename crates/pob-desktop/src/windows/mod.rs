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
mod place;
pub(crate) mod prompts;
/// One open window of the app, for the tests of the windows.
#[cfg(test)]
#[path = "../../tests/desktop/support/windows.rs"]
mod test_window;
mod tree_art;
pub mod updates;
pub mod welcome;
pub(crate) mod window_tabs;
pub mod zoom;

pub use agents::{McpEndpointStatus, default_endpoint_url, serve_agents};
pub use prompts::quit::is_quitting;
pub(crate) use prompts::quit::{self, QuitAnswer};

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, AppContext, Global, Task, TaskExt, TitlebarOptions, Window, WindowHandle, WindowId,
    WindowOptions,
};
use pob_core::Game;
use pob_session::database::wiki::Wiki;
use pob_session::poe_ninja::BuildLeagueSource;
use pob_session::poe_ninja::prices::PoeNinjaPrices;
use pob_session::settings::{LocationFile, WindowPlace};
use pob_session::{SessionError, SessionId, SessionKind, Sessions};
use pob_trade::TradeTransport;
use rustc_hash::FxHashMap;

use crate::actions::NewWindow;
use crate::app::DesktopApp;
use crate::app::Documents;
use crate::dialogs::similar_builds::leagues::PoeNinjaLeagues;
use crate::dialogs::trade::ninja::NinjaPrices;
use crate::dialogs::trade::site::TradeSite;
use crate::home::builds::import::opened_link::OpenedLinkQueue;
use crate::home::database::sections::wiki::WikiArticles;
use crate::rail::ToolId;
use crate::session::{GameDataLoad, ImportRequest, SessionController, StartupBuild};

/// Work that shows its result in a window of the app.
type WindowWork = Box<dyn FnOnce(&mut App)>;

/// The sessions of the process, the load of their game data, the session of each window, and the
/// location file of the user folder.
struct WindowSessions {
    sessions: Sessions,
    game_data: GameDataLoad,
    windows: FxHashMap<WindowId, SessionId>,
    location: LocationFile,
    /// Each window that is about to open has a clone, because GPUI opens it later.
    opening: Rc<()>,
    /// The work that waits for a window.
    waiting: Vec<WindowWork>,
}

impl WindowSessions {
    /// Whether a window of a session is open or about to open.
    fn has_window(&self) -> bool {
        !self.windows.is_empty() || Rc::strong_count(&self.opening) > 1
    }
}

impl Global for WindowSessions {}

/// The ways of the app to the sites that it gets data from. The tests give ways without the
/// network.
pub struct Sites {
    /// The trade site.
    pub trade: Arc<dyn TradeTransport>,
    /// The build leagues of poe.ninja.
    pub build_leagues: Arc<dyn BuildLeagueSource>,
    /// The item prices of poe.ninja.
    pub prices: Arc<PoeNinjaPrices>,
    /// The articles of the wikis.
    pub wiki: Arc<Wiki>,
}

/// Sets up the windows of `sessions`, whose game data loads from `data_dir` when the first window
/// opens. `location` records a change of the user folder, and `sites` gets the data of the trade
/// site, poe.ninja, and the wikis. It registers the [`NewWindow`] and [`crate::actions::Quit`]
/// actions, quits the app when the last window of a session closes, except while the app has its
/// icon in the tray, and shows the changes of agents in the windows.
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
    NinjaPrices::install(sites.prices, cx);
    WikiArticles::install(sites.wiki, cx);
    cx.set_global(WindowSessions {
        sessions,
        game_data,
        windows: FxHashMap::default(),
        location,
        opening: Rc::default(),
        waiting: Vec::new(),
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
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        overlay::documents::forget(id, cx);
        if cx.global::<WindowSessions>().windows.is_empty() && !runs_without_window(cx) {
            quit::commit(cx);
        }
    })
    .detach();
}

/// The sessions of the process.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) fn sessions(cx: &App) -> Sessions {
    cx.global::<WindowSessions>().sessions.clone()
}

/// Whether the app runs on when no window is open.
#[cfg(any(target_os = "macos", target_os = "windows"))]
fn runs_without_window(cx: &mut App) -> bool {
    overlay::tray::has_icon(cx)
}

/// Whether the app runs on when no window is open.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
const fn runs_without_window(_: &App) -> bool {
    false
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

/// Opens a session with a clean build of `game` or the `startup` build, and its documents.
fn open_documents(game: Game, startup: StartupBuild, cx: &mut App) -> (SessionId, Documents) {
    let state = cx.global::<WindowSessions>();
    let (id, session) = state.sessions.open(SessionKind::Window, game);
    let game_data = state.game_data.clone();
    let controller = cx.new(|cx| SessionController::new(session, game_data, startup, cx));
    (id, Documents::new(controller, cx))
}

/// Opens a window for the documents that only the overlay shows. Returns whether it has some.
#[cfg(any(target_os = "macos", target_os = "windows"))]
fn open_overlay_documents(cx: &mut App) -> bool {
    let Some(own) = overlay::documents::take(cx) else {
        return false;
    };
    open_window_on(move |_| own, ToolId::Builds, None, cx).detach_and_log_err(cx);
    true
}

/// Opens a window for the documents that only the overlay shows. Returns whether it has some.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
const fn open_overlay_documents(_: &App) -> bool {
    false
}

fn open_window_with(
    game: Game,
    startup: StartupBuild,
    tool: ToolId,
    initial_import: Option<ImportRequest>,
    cx: &mut App,
) -> Task<gpui::Result<WindowHandle<DesktopApp>>> {
    // The new window can replace its build, so the documents of the overlay get their own.
    open_overlay_documents(cx);
    open_window_on(
        move |cx| open_documents(game, startup, cx),
        tool,
        initial_import,
        cx,
    )
}

/// Opens a window for the documents that `open` gives when the window opens.
fn open_window_on(
    open: impl FnOnce(&mut App) -> (SessionId, Documents) + 'static,
    tool: ToolId,
    initial_import: Option<ImportRequest>,
    cx: &mut App,
) -> Task<gpui::Result<WindowHandle<DesktopApp>>> {
    let opening = Rc::clone(&cx.global::<WindowSessions>().opening);
    let place = cx.global::<WindowSessions>().sessions.window_place();
    cx.open_window(window_options(place.as_ref(), cx), move |window, cx| {
        let (id, documents) = open(cx);
        let state = cx.global_mut::<WindowSessions>();
        state.windows.insert(window.window_handle().window_id(), id);
        drop(opening);
        for work in std::mem::take(&mut state.waiting) {
            // The window can show the result when it is open.
            cx.defer(work);
        }
        let sessions = cx.global::<WindowSessions>().sessions.clone();
        let controller = documents.session.clone();
        cx.new(|cx| {
            place::remember(sessions.clone(), window, cx);
            cx.observe_window_activation(window, move |_, window, cx| {
                if window.is_window_active() {
                    sessions.set_window_focused(id);
                    motion::sync_reduce_motion(cx);
                }
            })
            .detach();
            let mut app = DesktopApp::new(documents, window, cx);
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

/// Opens a window when none is open, with the documents of the overlay, or else with the last saved
/// build as the first window of a launch. It does nothing before [`init`], while the welcome window
/// asks for the user folder.
pub fn ensure_window(cx: &mut App) {
    if cx
        .try_global::<WindowSessions>()
        .is_some_and(|state| !state.has_window())
        && !is_quitting(cx)
        && !open_overlay_documents(cx)
    {
        open_window(Game::Poe1, StartupBuild::LastBuild, cx).detach_and_log_err(cx);
    }
}

/// Brings the app and the window that the user used last to the front. It opens a window when none
/// is open. Windows can open that window behind other apps, so it also comes to the front.
fn show_window(cx: &mut App) {
    cx.activate(true);
    with_window(
        |cx| {
            if let Some(window) = last_used_window(cx) {
                let _ = window.update(cx, |_, window, _| window.activate_window());
            }
        },
        cx,
    );
}

/// The window that the user used last, or another one when that window is closed.
fn last_used_window(cx: &App) -> Option<WindowHandle<DesktopApp>> {
    let state = cx.try_global::<WindowSessions>()?;
    let focused = state.sessions.focused_window();
    let windows = || {
        cx.windows()
            .into_iter()
            .filter_map(|window| window.downcast::<DesktopApp>())
    };
    windows()
        .find(|window| state.windows.get(&window.window_id()) == focused.as_ref())
        .or_else(|| windows().next())
}

/// Runs `work` when a window is open to show its result. It opens a window when none is open. It
/// does nothing before [`init`].
fn with_window(work: impl FnOnce(&mut App) + 'static, cx: &mut App) {
    if !cx.has_global::<WindowSessions>() {
        return;
    }
    let state = cx.global_mut::<WindowSessions>();
    if state.windows.is_empty() {
        state.waiting.push(Box::new(work));
        ensure_window(cx);
    } else {
        work(cx);
    }
}

/// The window that shows a toast of the app: the window over the game, the active window, or else
/// the first window.
pub(crate) fn toast_window(cx: &App) -> Option<WindowId> {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    if let Some(window) = overlay::documents::window_over_game(cx) {
        return Some(window.window_id());
    }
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
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    let controllers = controllers
        .into_iter()
        .chain(overlay::documents::own_session(cx));
    for controller in controllers {
        controller.update(cx, SessionController::reload_library);
    }
    zoom::apply(cx);
    // The Automatic Updates item shows the setting of the new user folder.
    menus::refresh(cx);
}

/// The options of a new window at `place`.
fn window_options(place: Option<&WindowPlace>, cx: &App) -> WindowOptions {
    let (bounds, display_id) = place::open_at(place, cx);
    WindowOptions {
        window_bounds: Some(bounds),
        display_id,
        titlebar: Some(TitlebarOptions {
            title: Some("pobrs".into()),
            ..Default::default()
        }),
        #[cfg(target_os = "macos")]
        tabbing_identifier: Some("pobrs".into()),
        ..Default::default()
    }
}

/// Opens a window with a clean build of the game of the window in front, or of `PoE` 1 when no
/// window is active.
pub fn open_new_window(cx: &mut App) {
    open_new_window_for_tool(ToolId::Builds, cx);
}

/// The game of the window over the game, or else of the active window.
fn active_window_game(cx: &App) -> Game {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    if let Some(session) = overlay::documents::session_over_game(cx) {
        return session.read(cx).active_game();
    }
    cx.active_window()
        .and_then(|window| window.downcast::<DesktopApp>())
        .and_then(|window| window.read(cx).ok())
        .map_or(Game::Poe1, |app| app.session().read(cx).active_game())
}

/// Opens a new window positioned on `tool`, using the game of the active window (or `PoE` 1).
pub(crate) fn open_new_window_for_tool(tool: ToolId, cx: &mut App) {
    let opening = open_window_with(active_window_game(cx), StartupBuild::New, tool, None, cx);
    activate_when_open(opening, cx);
}

/// Brings `window` of the app to the front, also while a game is the active app, as it is under the
/// window of the overlay.
pub(crate) fn bring_to_front(window: &Window, cx: &App) {
    cx.activate(true);
    window.activate_window();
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
    activate_when_open(opening, cx);
}

/// Brings the window of `opening` to the front when it is open.
fn activate_when_open(opening: Task<gpui::Result<WindowHandle<DesktopApp>>>, cx: &App) {
    cx.spawn(async move |cx| {
        opening
            .await?
            .update(cx, |_, window, cx| bring_to_front(window, cx))
    })
    .detach_and_log_err(cx);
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
                bring_to_front(window, cx);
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

/// Serves a later launch of pobrs. Without `links`, it opens a window in front. Otherwise a window
/// opens the build of the newest link, as for a link that the operating system opens.
fn open_launch(links: Vec<String>, cx: &mut App) {
    if links.is_empty() {
        if cx.global::<WindowSessions>().has_window() {
            let game = active_window_game(cx);
            activate_when_open(open_window(game, StartupBuild::New, cx), cx);
        } else {
            show_window(cx);
        }
        return;
    }
    cx.global::<OpenedLinkQueue>().links.push(links);
    cx.activate(true);
    open_links(cx);
}

/// Opens the build of the newest link of the [`OpenedLinkQueue`] in the active window. When no
/// window is active, it shows one, because a window takes the links when it is active.
pub fn open_links(cx: &mut App) {
    OpenedLinkQueue::notify(cx);
    let has_active_window = cx
        .active_window()
        .is_some_and(|window| window.downcast::<DesktopApp>().is_some());
    if !has_active_window {
        show_window(cx);
    }
}
