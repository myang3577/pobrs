//! Entry point for the `pobrs` GPUI desktop application.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::cell::OnceCell;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;

use gpui::{App, AsyncApp, Menu, MenuItem};
use gpui_platform::application;
use pob_build::build_planner_default_dir;
use pob_core::Game;
use pob_desktop::instance::{self, Claim, Instance};
use pob_desktop::tabs::import::opened_link::OpenedLinkQueue;
use pob_desktop::tabs::import::planner::BuildPlannerDir;
use pob_desktop::{GameAssets, StartupBuild, actions, bundled_data, windows};
use pob_session::Sessions;
use pob_session::import::OpenedLinks;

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
    cx.set_menus(vec![
        Menu {
            name: "pobrs".into(),
            items: vec![MenuItem::action("Quit pobrs", actions::Quit)],
            disabled: false,
        },
        Menu {
            name: "File".into(),
            items: vec![MenuItem::action("New Window", actions::NewWindow)],
            disabled: false,
        },
        #[cfg(target_os = "macos")]
        Menu {
            name: "Window".into(),
            items: vec![
                MenuItem::action("Show Next Tab", actions::ShowNextTab),
                MenuItem::action("Show Previous Tab", actions::ShowPreviousTab),
                MenuItem::action("Merge All Windows", actions::MergeAllWindows),
                MenuItem::action("Move Tab to New Window", actions::MoveTabToNewWindow),
                MenuItem::action("Show All Tabs", actions::ShowAllTabs),
            ],
            disabled: false,
        },
    ]);
}

fn main() -> ExitCode {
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

/// Runs the app as the first process, which serves later launches through `instance`.
fn run(data_dir: &Path, instance: Instance, links: Vec<String>) {
    pob_format::init_system_locale();
    let sessions = Sessions::new(data_dir.join("builds"), data_dir.join("settings.json"));
    let endpoint = pob_mcp::start(sessions.clone());
    let asset_source = GameAssets::new(sessions.assets().clone());
    let opened_links = OpenedLinks::from_args(links);
    let (launch_sender, launches) = async_channel::unbounded();
    instance.serve(move |links| launch_sender.send_blocking(links).is_ok());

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
        windows::init(sessions, bundled_data::dir(), cx);
        let first_window = windows::open_window(Game::Poe1, StartupBuild::LastBuild, cx);
        windows::serve_agents(endpoint, first_window, cx);
        windows::serve_launches(launches, cx);
        cx.activate(true);
    });
}
