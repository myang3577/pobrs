//! Places on the screen on Windows, in pixels from the top left of the main display.

use gpui::{App, Bounds, DisplayId, Point, point, size};
use winsafe::{GetCursorPos, HMONITOR, HWND, HwndPlace, POINT, RECT, SIZE, co};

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

/// Moves the window of the app with the title `title` to `to`.
pub(in crate::windows::overlay::input) fn move_window(title: &str, to: Bounds<f64>) {
    if let Ok(Some(window)) = HWND::FindWindow(None, Some(title)) {
        let corner = pixel(point(to.size.width, to.size.height));
        let _ = window.SetWindowPos(
            HwndPlace::None,
            pixel(to.origin),
            SIZE::with(corner.x, corner.y),
            co::SWP::NOACTIVATE | co::SWP::NOZORDER,
        );
    }
}

/// The place on the screen of the content of the window that has the keyboard, in pixels. The mouse
/// events have the same unit.
pub(in crate::windows::overlay::input) fn frontmost_window() -> Option<Bounds<f64>> {
    let window = HWND::GetForegroundWindow()?;
    let content = window.ClientToScreenRc(window.GetClientRect().ok()?).ok()?;
    Some(bounds_of(content))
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
