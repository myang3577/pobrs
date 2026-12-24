//! The zoom of the whole app, as in a browser: text, controls, and canvases all get larger or
//! smaller, and stay sharp.
//!
//! GPUI has no zoom, but it lays out and paints at the scale factor that the platform reports.
//! [`platform`] wraps the platform of the system and reports that factor times the zoom.

mod input;
mod platform;
mod window;

use std::cell::Cell;
use std::rc::Rc;

use gpui::{App, Bounds, Global, Pixels, Platform, Point};

/// The zoom of the app, which the windows share.
type ZoomFactor = Rc<Cell<f32>>;

/// The zoom of the app. Without it, as in a test, the zoom is 1.
struct Zoom(ZoomFactor);

impl Global for Zoom {}

/// The handle that connects the app to its zoomed platform. Give it to [`init`].
pub struct ZoomHandle(ZoomFactor);

/// A platform like `platform` whose windows have the zoom of the app, and its handle.
#[must_use]
pub fn platform(platform: Rc<dyn Platform>) -> (Rc<dyn Platform>, ZoomHandle) {
    let zoom = Rc::new(Cell::new(1.));
    let zoomed = platform::ZoomedPlatform {
        inner: platform,
        zoom: Rc::clone(&zoom),
    };
    (Rc::new(zoomed), ZoomHandle(zoom))
}

/// Lets [`set`] change the zoom of the platform of `handle`.
pub fn init(handle: ZoomHandle, cx: &mut App) {
    cx.set_global(Zoom(handle.0));
}

/// The zoom of the app. 1 is the size of the system.
#[must_use]
pub fn factor(cx: &App) -> f32 {
    cx.try_global::<Zoom>().map_or(1., |zoom| zoom.0.get())
}

/// Sets the zoom of all windows. Does nothing in an app without a zoomed platform.
pub fn set(factor: f32, cx: &mut App) {
    let Some(zoom) = cx.try_global::<Zoom>() else {
        return;
    };
    if zoom.0.replace(factor).to_bits() == factor.to_bits() {
        return;
    }
    // The window that handles the current event is busy until the event ends.
    cx.defer(|cx| {
        for window in cx.windows() {
            let _ = window.update(cx, |_, window, cx| window.bounds_changed(cx));
        }
    });
}

/// `bounds` of the app in the pixels of its window, for the input method of the system.
pub(crate) fn to_window(bounds: Bounds<Pixels>, cx: &App) -> Bounds<Pixels> {
    let zoom = factor(cx);
    bounds.map(|length| length * zoom)
}

/// A `position` in the pixels of its window as a position of the app.
pub(crate) fn from_window(position: Point<Pixels>, cx: &App) -> Point<Pixels> {
    let zoom = factor(cx);
    position.map(|length| length / zoom)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui::{Bounds, TestAppContext, point, px, size};

    use super::{ZoomHandle, factor, from_window, init, set, to_window};

    #[gpui::test]
    fn the_input_method_gets_positions_of_the_window(cx: &mut TestAppContext) {
        let bounds = Bounds::new(point(px(10.), px(20.)), size(px(4.), px(8.)));
        cx.update(|cx| {
            set(2., cx);
            assert_eq!(factor(cx).to_bits(), 1_f32.to_bits(), "no zoomed platform");
            assert_eq!(to_window(bounds, cx), bounds);

            init(ZoomHandle(Rc::new(Cell::new(1.))), cx);
            set(1.5, cx);
            let shown = Bounds::new(point(px(15.), px(30.)), size(px(6.), px(12.)));
            assert_eq!(to_window(bounds, cx), shown);
            assert_eq!(from_window(shown.origin, cx), bounds.origin);
        });
    }
}
