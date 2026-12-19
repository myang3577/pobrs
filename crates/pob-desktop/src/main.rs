//! Entry point for the `pobrs` GPUI desktop application.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::cell::OnceCell;
use std::io::{self, Write};
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{
    App, AppContext, AsyncApp, Bounds, Menu, MenuItem, TaskExt, TitlebarOptions, WindowBounds,
    WindowOptions, px, size,
};
use gpui_platform::application;
use pob_build::build_planner_default_dir;
use pob_desktop::bundled_data;
use pob_desktop::tabs::import::opened_link::OpenedLinkQueue;
use pob_desktop::tabs::import::planner::BuildPlannerDir;
use pob_desktop::{DesktopApp, GameAssets, SessionController, actions, register_quit_handler};
use pob_session::import::OpenedLinks;
use pob_session::{SessionKind, Sessions};

const APP_IDENTIFIER: &str = "com.myang3577.pobrs";
const WINDOW_WIDTH: f32 = 1280.0;
const WINDOW_HEIGHT: f32 = 800.0;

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

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
            return PathBuf::from(xdg).join(APP_IDENTIFIER);
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join(APP_IDENTIFIER);
        }
    }

    std::env::temp_dir().join("pobrs")
}

fn init_app(cx: &mut App) {
    if let Err(err) = rubigo::init(cx) {
        let _ = writeln!(io::stderr(), "failed to initialize theme: {err}");
        std::process::exit(1);
    }
    actions::bind_keys(cx);
    register_quit_handler(cx);
    cx.set_menus(vec![Menu {
        name: "pobrs".into(),
        items: vec![MenuItem::action("Quit pobrs", actions::Quit)],
        disabled: false,
    }]);
}

fn main() {
    let data_dir = app_data_dir();
    let sessions = Sessions::new(data_dir.join("builds"), data_dir.join("settings.json"));
    let (_, session) = sessions.open(SessionKind::Window);
    let asset_source = GameAssets::new(sessions.assets().clone());
    let opened_links = OpenedLinks::from_args(std::env::args().skip(1));

    let app = application().with_assets(asset_source);
    let received = opened_links.clone();
    let running_app = Rc::new(OnceCell::<AsyncApp>::new());
    let callback_app = Rc::clone(&running_app);
    app.on_open_urls(move |urls| {
        received.push(urls);
        if let Some(cx) = callback_app.get() {
            let app = cx.clone();
            cx.foreground_executor()
                .spawn(async move {
                    app.update(OpenedLinkQueue::notify);
                })
                .detach();
        }
    });
    app.run(move |cx: &mut App| {
        init_app(cx);
        cx.set_global(OpenedLinkQueue(opened_links));
        let _ = running_app.set(cx.to_async());
        if let Some(home) = std::env::home_dir() {
            let dir = build_planner_default_dir(&home.to_string_lossy());
            cx.set_global(BuildPlannerDir(dir));
        }
        let session =
            cx.new(|cx| SessionController::new(sessions, session, bundled_data::dir(), cx));
        let bounds = Bounds::centered(None, size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("pobrs".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |window, cx| cx.new(|cx| DesktopApp::new(session, window, cx)),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
