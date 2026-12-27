//! The icon and its menu on macOS and Windows.

use std::cell::RefCell;
use std::sync::Arc;

use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIconBuilder, TrayIconEvent};

use super::{TrayCommand, TrayCommands, TrayIcon};

/// The icon of the process while it shows.
pub(super) struct NativeIcon(RefCell<Option<tray_icon::TrayIcon>>);

impl NativeIcon {
    /// Makes the icon, which does not show yet, and its commands. Call it on the main thread, once
    /// in a process.
    pub(super) fn new() -> (Self, TrayCommands) {
        let (sender, commands) = async_channel::unbounded();
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            let command = TrayCommand::ALL
                .into_iter()
                .find(|command| event.id == command.label());
            if let Some(command) = command {
                let _ = sender.try_send(command);
            }
        })));
        // Without a handler, the library keeps each move of the pointer over the icon in memory.
        TrayIconEvent::set_event_handler(Some(|_| {}));
        (Self(RefCell::default()), commands)
    }
}

impl TrayIcon for NativeIcon {
    fn show(&self) -> bool {
        let icon = build();
        let is_shown = icon.is_some();
        self.0.replace(icon);
        is_shown
    }

    fn hide(&self) {
        self.0.replace(None);
    }
}

fn build() -> Option<tray_icon::TrayIcon> {
    let open = item(TrayCommand::Open);
    let overlay = TrayCommand::OverlayOff.label();
    let overlay = CheckMenuItem::with_id(overlay, overlay, true, true, None);
    let quit = item(TrayCommand::Quit);
    let separator = PredefinedMenuItem::separator();
    let menu = Menu::with_items(&[&open, &overlay, &separator, &quit]).ok()?;
    let builder = TrayIconBuilder::new().with_menu(Box::new(menu));
    let icon = with_art(builder)?.build().ok()?;
    // On Windows, `build` succeeds also when the tray refuses the icon, but a change of an icon
    // that is not in the tray fails.
    icon.set_tooltip(Some("pobrs")).ok()?;
    Some(icon)
}

fn item(command: TrayCommand) -> MenuItem {
    MenuItem::with_id(command.label(), command.label(), true, None)
}

/// Adds a template image, which macOS draws in the color of the menu bar.
#[cfg(target_os = "macos")]
fn with_art(builder: TrayIconBuilder) -> Option<TrayIconBuilder> {
    const TEMPLATE: &[u8] = include_bytes!("../../../../icons/tray-macos.png");
    const PIXELS_PER_POINT: f64 = 2.;
    let art = image::load_from_memory(TEMPLATE).ok()?.into_rgba8();
    let (width, height) = art.dimensions();
    let icon = Icon::from_rgba_with_scale(art.into_raw(), width, height, PIXELS_PER_POINT).ok()?;
    Some(builder.with_icon_templated(icon))
}

/// Adds the app icon of the executable, which has an image for each size of a tray.
#[cfg(target_os = "windows")]
fn with_art(builder: TrayIconBuilder) -> Option<TrayIconBuilder> {
    /// The number of the icon in `packaging/pobrs.rc`.
    const APP_ICON: u16 = 1;
    let icon = Icon::from_resource(APP_ICON, None).ok()?;
    Some(builder.with_icon(icon))
}
