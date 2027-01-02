//! Places on the screen on Windows, in pixels from the top left of the main display.

use gpui::{App, Bounds, DisplayId, Point, point, size};
use winsafe::{DwmAttr, GetCursorPos, HMONITOR, HWND, HwndPlace, POINT, RECT, SIZE, SysResult, co};

use super::Screen;

/// The place of the cursor.
pub(in crate::windows::overlay::input) fn cursor() -> Option<Point<f64>> {
    let at = GetCursorPos().ok()?;
    Some(point(at.x.into(), at.y.into()))
}

/// The display that shows `at`.
pub(in crate::windows::overlay::input) fn screen_at(at: Point<f64>, cx: &App) -> Option<Screen> {
    let monitor = HMONITOR::MonitorFromPoint(pixel(at), co::MONITOR::DEFAULTTONEAREST);
    let pixels = bounds_of(monitor.GetMonitorInfo().ok()?.rcMonitor);
    let id = u64::try_from(monitor.ptr().addr()).ok()?;
    let display = cx.find_display(DisplayId::new(id))?;
    Some(Screen {
        display: display.id(),
        origin: Point::default(),
        scale: pixels.size.width / f64::from(display.bounds().size.width),
    })
}

/// Moves the window of the app with the title `title`, so that its content is at `to`.
pub(in crate::windows::overlay::input) fn move_window(title: &str, to: Bounds<f64>) {
    if let Ok(Some(window)) = HWND::FindWindow(None, Some(title)) {
        // Windows changes the size of a window that comes to a display with another scale, so the
        // second move sets the size again.
        let _ = move_content(&window, to).and_then(|()| move_content(&window, to));
    }
}

/// Moves `window` so that its content is at `to`. A window without a title bar still has a frame at
/// its other edges, which the user does not see.
fn move_content(window: &HWND, to: Bounds<f64>) -> SysResult<()> {
    let outside = bounds_of(window.GetWindowRect()?);
    let content = content_of(window)?;
    let origin = to.origin + (outside.origin - content.origin);
    let corner = pixel(point(
        to.size.width + outside.size.width - content.size.width,
        to.size.height + outside.size.height - content.size.height,
    ));
    window.SetWindowPos(
        HwndPlace::None,
        pixel(origin),
        SIZE::with(corner.x, corner.y),
        co::SWP::NOACTIVATE | co::SWP::NOZORDER,
    )
}

/// Shows the window of the app with the title `title` above the other windows of the overlay. It
/// takes no keyboard, and Windows does not animate it.
pub(in crate::windows::overlay::input) fn show_window(title: &str) {
    if let Ok(Some(window)) = HWND::FindWindow(None, Some(title)) {
        let _ = window.DwmSetWindowAttribute(DwmAttr::TransitionsForceDisabled(true));
        window.ShowWindow(co::SW::SHOWNOACTIVATE);
        let _ = window.SetWindowPos(
            HwndPlace::None,
            POINT::default(),
            SIZE::default(),
            co::SWP::NOACTIVATE | co::SWP::NOMOVE | co::SWP::NOSIZE,
        );
    }
}

/// Hides the window of the app with the title `title`. Windows does not animate it.
pub(in crate::windows::overlay::input) fn hide_window(title: &str) {
    if let Ok(Some(window)) = HWND::FindWindow(None, Some(title)) {
        let _ = window.DwmSetWindowAttribute(DwmAttr::TransitionsForceDisabled(true));
        window.ShowWindow(co::SW::HIDE);
    }
}

/// Lets the mouse through the window of the app with the title `title`. Windows does this only for
/// a layered window.
pub(in crate::windows::overlay::input) fn pass_mouse(title: &str) {
    if let Ok(Some(window)) = HWND::FindWindow(None, Some(title)) {
        window.set_style_ex(window.style_ex() | co::WS_EX::LAYERED | co::WS_EX::TRANSPARENT);
    }
}

/// The place on the screen of the content of the window that has the keyboard, in pixels. The mouse
/// events have the same unit.
pub(in crate::windows::overlay::input) fn frontmost_window() -> Option<Bounds<f64>> {
    let window = HWND::GetForegroundWindow()?;
    content_of(&window).ok()
}

/// The place on the screen of the content of `window`.
fn content_of(window: &HWND) -> SysResult<Bounds<f64>> {
    Ok(bounds_of(window.ClientToScreenRc(window.GetClientRect()?)?))
}

fn bounds_of(rect: RECT) -> Bounds<f64> {
    Bounds {
        origin: point(rect.left.into(), rect.top.into()),
        size: size(
            (rect.right - rect.left).into(),
            (rect.bottom - rect.top).into(),
        ),
    }
}

/// The pixel at `at`.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a place on the screen is much smaller than the largest number"
)]
fn pixel(at: Point<f64>) -> POINT {
    POINT::with(at.x.round() as i32, at.y.round() as i32)
}
