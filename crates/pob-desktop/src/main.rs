//! Entry point for the `pobrs` GPUI desktop application.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::cell::OnceCell;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{App, Application, AsyncApp};
use gpui_platform::current_platform;
use pob_build::build_planner_default_dir;
use pob_core::Game;
use pob_desktop::header::share::planner::BuildPlannerDir;
use pob_desktop::home::builds::import::opened_link::OpenedLinkQueue;
use pob_desktop::install::instance::{self, Claim, Instance};
use pob_desktop::install::updater::Updater;
use pob_desktop::install::{bundled_data, link_handler};
use pob_desktop::windows::welcome::{self, StartApp};
use pob_desktop::windows::{Sites, crash};
use pob_desktop::{GameAssets, StartupBuild, actions, windows};
use pob_session::assets::AssetStore;
use pob_session::database::wiki::{Wiki, WikiHttps};
use pob_session::import::{OpenedLinks, TradeHttps};
use pob_session::poe_ninja::PoeNinjaHttps;
use pob_session::poe_ninja::prices::PoeNinjaPrices;
use pob_session::settings::{LocationFile, UserFolderProblem};
use pob_session::{BuildSession, Sessions};
use pob_trade::SystemClock;

#[cfg(any(target_os = "macos", target_os = "windows"))]
const APP_IDENTIFIER: &str = "com.myang3577.pobrs";

fn app_data_dir() -> PathBuf {
    #[cfg(target_os = "macos")]
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join(APP_IDENTIFIER);
    }

    #[cfg(target_os = "windows")]
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return PathBuf::from(appdata).join(APP_IDENTIFIER);
    }

    std::env::temp_dir().join("pobrs")
}

fn init_app(cx: &mut App) {
    if let Err(err) = rubigo::init(cx) {
        let _ = writeln!(io::stderr(), "failed to initialize theme: {err}");
        std::process::exit(1);
    }
    actions::bind_keys(cx);
    windows::menus::init(cx);
}

fn main() -> ExitCode {
    crash::install();
    let data_dir = app_data_dir();
    let links = OpenedLinks::from_args(std::env::args().skip(1)).take();
    match instance::claim(&data_dir) {
        Ok(Claim::First(instance)) => {
            run(&data_dir, instance, links);
            ExitCode::SUCCESS
        }
        Ok(Claim::Running) => match instance::hand_off(&data_dir, links) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                let _ = writeln!(io::stderr(), "{err}");
                ExitCode::FAILURE
            }
        },
        Err(err) => {
            let _ = writeln!(
                io::stderr(),
                "cannot take the instance lock in {}: {err}",
                data_dir.display()
            );
            ExitCode::FAILURE
        }
    }
}

/// Runs the app as the first process, which serves later launches through `instance`. Without a
/// usable user folder, the welcome window asks for one before the app starts.
fn run(data_dir: &Path, instance: Instance, links: Vec<String>) {
    pob_format::init_system_locale();
    let location = LocationFile::new(data_dir);
    let app_data_dir = data_dir.to_path_buf();
    let assets = AssetStore::default();
    let asset_source = GameAssets::new(assets.clone());
    let opened_links = OpenedLinks::from_args(links);
    let (launch_sender, launches) = async_channel::unbounded();
    instance.serve(move |links| launch_sender.send_blocking(links).is_ok());

    let (platform, zoom) = rubigo::zoom::platform(current_platform(false));
    let app = Application::with_platform(platform).with_assets(asset_source);
    let received = opened_links.clone();
    let running_app = Rc::new(OnceCell::<AsyncApp>::new());
    let callback_app = Rc::clone(&running_app);
    app.on_open_urls(move |urls| {
        received.push(urls);
        if let Some(cx) = callback_app.get() {
            let app = cx.clone();
            cx.foreground_executor()
                .spawn(async move {
                    app.update(windows::open_links);
                })
                .detach();
        }
    });
    // A click on the Dock icon while no window shows.
    app.on_reopen(windows::ensure_window);
    app.run(move |cx: &mut App| {
        // GPUI would quit when the last window closes, and pobrs has its own rule.
        #[cfg(target_os = "windows")]
        cx.set_quit_mode(gpui::QuitMode::Explicit);
        init_app(cx);
        windows::zoom::init(zoom, cx);
        cx.set_global(OpenedLinkQueue {
            links: opened_links,
            download: Arc::new(BuildSession::download_build_link),
        });
        let _ = running_app.set(cx.to_async());
        if let Some(home) = std::env::home_dir() {
            let dir = build_planner_default_dir(&home.to_string_lossy());
            cx.set_global(BuildPlannerDir(dir));
        }
        let app_location = location.clone();
        let start: StartApp = Box::new(move |sessions, cx| {
            let endpoint = pob_mcp::start(sessions.clone());
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            let overlay_sessions = sessions.clone();
            let prices = Arc::new(PoeNinjaPrices::new(
                Arc::new(PoeNinjaHttps),
                Arc::new(SystemClock),
                &app_data_dir,
            ));
            windows::init(
                sessions,
                bundled_data::dir(),
                app_location,
                Sites {
                    trade: Arc::new(TradeHttps),
                    build_leagues: Arc::new(PoeNinjaHttps),
                    prices: Arc::clone(&prices),
                    wiki: Arc::new(Wiki::new(Arc::new(WikiHttps))),
                },
                cx,
            );
            let first_window = windows::open_window(Game::Poe1, StartupBuild::LastBuild, cx);
            windows::serve_agents(endpoint, first_window, cx);
            windows::serve_launches(launches, cx);
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            if let Err(err) = windows::overlay::start(overlay_sessions, prices, cx) {
                let _ = writeln!(io::stderr(), "{err}");
            }
            cx.activate(true);
            // A development build, or a platform without a release payload, does not update.
            if let Ok(updater) = Updater::for_this_app(app_data_dir.clone()) {
                windows::updates::start(updater, cx);
            }
            link_handler::claim_schemes(app_data_dir, cx);
        });
        match location.open() {
            Ok(folder) => start(Sessions::new(folder.root(), assets), cx),
            Err(UserFolderProblem::NotPicked) => {
                welcome::open(None, location, assets, start, cx);
                cx.activate(true);
            }
            Err(UserFolderProblem::Unusable(problem)) => {
                welcome::open(Some(problem), location, assets, start, cx);
                cx.activate(true);
            }
        }
    });
}
