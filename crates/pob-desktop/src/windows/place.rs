//! The place of the windows on the displays. A new window opens where the user left the last one.

use std::cell::Cell;
use std::time::Duration;

use gpui::{
    App, AppContext, Bounds, Context, DisplayId, Pixels, Window, WindowBounds, point, px, size,
};
use pob_session::Sessions;
use pob_session::settings::WindowPlace;

/// The size of the first window.
const WIDTH_PX: f32 = 1440.;
const HEIGHT_PX: f32 = 900.;
/// How long a window stays in its place before the settings keep it. A drag moves it many times.
const SAVE_DELAY: Duration = Duration::from_millis(500);

/// The bounds and the display of a new window. Without `place`, it is in the middle of the main
/// display, and maximized on Windows, where apps with many panels usually open so. A window whose
/// place is not on a display is in the middle.
pub(super) fn open_at(place: Option<&WindowPlace>, cx: &App) -> (WindowBounds, Option<DisplayId>) {
    let Some(place) = place else {
        let bounds = Bounds::centered(None, size(px(WIDTH_PX), px(HEIGHT_PX)), cx);
        return (bounds_of(bounds, cfg!(target_os = "windows")), None);
    };
    let display = cx.displays().into_iter().find(|display| {
        let uuid = display.uuid();
        uuid.is_ok_and(|uuid| uuid.to_string() == place.display)
    });
    let display_id = display.as_ref().map(|display| display.id());
    let kept = place_bounds(place);
    let bounds = display
        .map(|display| display.visible_bounds())
        .filter(|visible| {
            visible.contains(&kept.center())
                && kept.size.width <= visible.size.width
                && kept.size.height <= visible.size.height
        })
        .map_or_else(|| Bounds::centered(display_id, kept.size, cx), |_| kept);
    (bounds_of(bounds, place.is_maximized), display_id)
}

const fn bounds_of(bounds: Bounds<Pixels>, is_maximized: bool) -> WindowBounds {
    if is_maximized {
        WindowBounds::Maximized(bounds)
    } else {
        WindowBounds::Windowed(bounds)
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "The places on displays are small."
)]
fn place_bounds(place: &WindowPlace) -> Bounds<Pixels> {
    Bounds::new(
        point(px(place.x as f32), px(place.y as f32)),
        size(px(place.width as f32), px(place.height as f32)),
    )
}

/// Keeps the place of `window` in the settings after the user moves or resizes it.
pub(super) fn remember<V: 'static>(sessions: Sessions, window: &mut Window, cx: &Context<V>) {
    let saving = Cell::new(None);
    cx.observe_window_bounds(window, move |_, window, cx| {
        let sessions = sessions.clone();
        // A new change stops the save of the last one.
        saving.set(Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(SAVE_DELAY).await;
            let place = this.update_in(cx, |_, window, cx| place_of(window, cx));
            if let Ok(Some(place)) = place {
                // The app works without the place, so an error of the settings file does not show.
                let save = async move { sessions.set_window_place(place).ok() };
                cx.background_spawn(save).await;
            }
        })));
    })
    .detach();
}

/// The place of `window`. `None` for a window that is minimized or in full screen: the place from
/// before stays.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "The places on displays are small, and a size is not negative."
)]
fn place_of(window: &Window, cx: &App) -> Option<WindowPlace> {
    // Windows moves a minimized window off the displays. On macOS, a window behind another one is
    // also not visible, and its place is right.
    if cfg!(target_os = "windows") && !window.visibility().is_visible() {
        return None;
    }
    let (bounds, is_maximized) = match window.window_bounds() {
        WindowBounds::Windowed(bounds) => (bounds, false),
        WindowBounds::Maximized(bounds) => (bounds, true),
        WindowBounds::Fullscreen(_) => return None,
    };
    let height = f32::from(bounds.size.height) - title_bar_height();
    Some(WindowPlace {
        display: window.display(cx)?.uuid().ok()?.to_string(),
        x: f32::from(bounds.origin.x).round() as i32,
        y: f32::from(bounds.origin.y).round() as i32,
        width: f32::from(bounds.size.width).round() as u32,
        height: height.round() as u32,
        is_maximized,
    })
}

/// The height of the title bar in the bounds of a window. GPUI gives the bounds with it, but opens
/// a window whose content has the size of the bounds, so the window would grow at each launch.
#[cfg(target_os = "macos")]
#[expect(clippy::cast_possible_truncation, reason = "The height is small.")]
fn title_bar_height() -> f32 {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSWindow, NSWindowStyleMask};
    use objc2_foundation::NSRect;

    // The tests do not run on the main thread, and their windows have no title bar.
    MainThreadMarker::new().map_or(0., |main_thread| {
        let content = NSRect::default();
        let frame = NSWindow::frameRectForContentRect_styleMask(
            content,
            NSWindowStyleMask::Titled,
            main_thread,
        );
        frame.size.height as f32
    })
}

/// The height of the title bar in the bounds of a window, which are the bounds of the content.
#[cfg(not(target_os = "macos"))]
const fn title_bar_height() -> f32 {
    0.
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, TestAppContext, WindowBounds, point, px, size};
    use pob_session::settings::WindowPlace;

    use super::open_at;

    /// A place on the display `display`. The test display has 1920x1080 pixels.
    fn place(display: &str, x: i32) -> WindowPlace {
        WindowPlace {
            display: display.to_owned(),
            x,
            y: 50,
            width: 1000,
            height: 700,
            is_maximized: true,
        }
    }

    #[gpui::test]
    fn a_window_opens_at_its_place_on_its_display(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let display = cx.primary_display();
            let uuid = display.as_ref().and_then(|display| display.uuid().ok());
            let uuid = uuid.map_or_default(|uuid| uuid.to_string());
            let kept = Bounds::new(point(px(100.), px(50.)), size(px(1000.), px(700.)));
            let id = display.map(|display| display.id());
            assert_eq!(
                open_at(Some(&place(&uuid, 100)), cx),
                (WindowBounds::Maximized(kept), id)
            );
            let centered = Bounds::centered(None, kept.size, cx);
            assert_eq!(
                open_at(Some(&place(&uuid, 5000)), cx),
                (WindowBounds::Maximized(centered), id)
            );
            assert_eq!(
                open_at(Some(&place("no such display", 100)), cx),
                (WindowBounds::Maximized(centered), None)
            );
        });
    }
}
