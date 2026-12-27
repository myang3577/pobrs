//! The icon of pobrs in the macOS menu bar and the Windows tray. It shows while the overlay is on,
//! and then the app runs on after its last window closes. [`TrayIcon`] has the system calls, so
//! that the tests show no icon.

mod native;
#[cfg(test)]
pub(in crate::windows) mod tests;

use std::time::Duration;

use gpui::{App, Global, Task};
use pob_session::Sessions;
use rubigo::Toasts;

use crate::windows::quit::{self, QuitPurpose};
use crate::windows::{ensure_window, is_quitting, show_window, toast_window, updates, with_window};

use native::NativeIcon;

/// The time between two looks at the overlay setting. The settings page and another user folder can
/// change it.
const SETTING_INTERVAL: Duration = Duration::from_millis(200);

/// An item of the menu of the icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TrayCommand {
    /// Shows a window of the app, and checks for updates.
    Open,
    /// Turns the overlay off. The icon shows only while the overlay is on, so the item has no other
    /// use.
    OverlayOff,
    /// Quits the app.
    Quit,
}

impl TrayCommand {
    const ALL: [Self; 3] = [Self::Open, Self::OverlayOff, Self::Quit];

    /// The text of the item, which is also its ID.
    const fn label(self) -> &'static str {
        match self {
            Self::Open => "Open pobrs",
            Self::OverlayOff => "Overlay",
            Self::Quit => "Quit pobrs",
        }
    }
}

/// The items that the user chose in the menu.
type TrayCommands = async_channel::Receiver<TrayCommand>;

/// The icon in the menu bar or the tray.
trait TrayIcon {
    /// Shows the icon with a new menu, also when it shows already. Returns `false` if the system
    /// refuses it.
    fn show(&self) -> bool;

    /// Removes the icon.
    fn hide(&self);
}

/// The icon of the process and the setting that it follows.
struct Tray {
    sessions: Sessions,
    icon: Box<dyn TrayIcon>,
    is_shown: bool,
    _setting: Task<()>,
    _commands: Task<()>,
}

impl Global for Tray {}

/// Shows the icon while the overlay is on in the settings of `sessions`.
pub(super) fn start(sessions: Sessions, cx: &mut App) {
    let (icon, commands) = NativeIcon::new();
    start_with(sessions, Box::new(icon), commands, cx);
}

fn start_with(sessions: Sessions, icon: Box<dyn TrayIcon>, commands: TrayCommands, cx: &mut App) {
    let setting = cx.spawn(async move |cx| {
        loop {
            cx.update(follow_setting);
            cx.background_executor().timer(SETTING_INTERVAL).await;
        }
    });
    let receiver = cx.spawn(async move |cx| {
        while let Ok(command) = commands.recv().await {
            cx.update(|cx| run(command, cx));
        }
    });
    cx.set_global(Tray {
        sessions,
        icon,
        is_shown: false,
        _setting: setting,
        _commands: receiver,
    });
    // Windows keeps the icon of an ended process until the pointer moves over it.
    cx.on_app_quit(|cx| {
        cx.global::<Tray>().icon.hide();
        async {}
    })
    .detach();
}

/// Whether the icon shows, so that the user can reach the app without a window.
pub(in crate::windows) fn has_icon(cx: &mut App) -> bool {
    // The setting can change just before the last window closes.
    sync_icon(cx);
    cx.try_global::<Tray>().is_some_and(|tray| tray.is_shown)
}

/// Shows or removes the icon after a change of the setting. When the icon goes away and no window
/// is open, a window opens, so that the user can still reach the app.
fn follow_setting(cx: &mut App) {
    if sync_icon(cx) {
        ensure_window(cx);
    }
}

/// Makes the icon follow the setting. Returns whether it removed the icon.
fn sync_icon(cx: &mut App) -> bool {
    let Some(tray) = cx.try_global::<Tray>() else {
        return false;
    };
    let was_shown = tray.is_shown;
    if tray.sessions.overlay().enabled() == was_shown {
        return false;
    }
    let tray = cx.global_mut::<Tray>();
    if was_shown {
        tray.icon.hide();
        tray.is_shown = false;
    } else {
        tray.is_shown = tray.icon.show();
    }
    was_shown
}

fn run(command: TrayCommand, cx: &mut App) {
    match command {
        TrayCommand::Open => {
            show_window(cx);
            with_window(updates::check_automatically, cx);
        }
        TrayCommand::OverlayOff => turn_overlay_off(cx),
        TrayCommand::Quit => {
            quit::request(QuitPurpose::Quit, cx);
            if !is_quitting(cx) {
                // A window asks about its unsaved changes, and another app can be in front of it.
                cx.activate(true);
            }
        }
    }
}

fn turn_overlay_off(cx: &mut App) {
    let sessions = &cx.global::<Tray>().sessions;
    let mut settings = sessions.overlay();
    settings.set_enabled(false);
    if let Err(err) = sessions.set_overlay(settings) {
        // The overlay stays on, but the system removed the check mark of the item.
        let tray = cx.global_mut::<Tray>();
        tray.is_shown = tray.icon.show();
        let message = format!("Couldn't turn off the overlay\n{err}");
        with_window(
            |cx| {
                if let Some(window) = toast_window(cx) {
                    Toasts::add(window, message, cx);
                }
            },
            cx,
        );
    }
    follow_setting(cx);
}
