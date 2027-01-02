//! Places on the screen on macOS, in points from the top left of the main display.

use core_foundation::base::CFType;
use core_foundation::dictionary::CFDictionary;
use core_foundation::number::CFNumber;
use core_foundation::string::CFString;
use core_graphics::display::CGDisplay;
use core_graphics::event::CGEvent;
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
use core_graphics::geometry::CGRect;
use core_graphics::window::{
    create_description_from_array, create_window_list, kCGNullWindowID,
    kCGWindowListExcludeDesktopElements, kCGWindowListOptionOnScreenOnly,
};
use gpui::{App, Bounds, DisplayId, Point, point, size};
use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSWindow, NSWindowAnimationBehavior, NSWorkspace};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize};

use super::Screen;

/// The place of the cursor.
pub(in crate::windows::overlay::input) fn cursor() -> Option<Point<f64>> {
    let source = CGEventSource::new(CGEventSourceStateID::CombinedSessionState).ok()?;
    let at = CGEvent::new(source).ok()?.location();
    Some(point(at.x, at.y))
}

/// The display that shows `at`.
pub(in crate::windows::overlay::input) fn screen_at(at: Point<f64>, _: &App) -> Option<Screen> {
    let displays = CGDisplay::active_displays().ok()?;
    displays.into_iter().find_map(|id| {
        let bounds = bounds_of(CGDisplay::new(id).bounds());
        bounds.contains(&at).then(|| Screen {
            display: DisplayId::new(id.into()),
            origin: bounds.origin,
            scale: 1.0,
        })
    })
}

/// Moves the window of the app with the title `title` to `to`.
pub(in crate::windows::overlay::input) fn move_window(title: &str, to: Bounds<f64>) {
    if let Some(window) = own_window(title) {
        // AppKit counts from the bottom left of the main display to the bottom left of a window.
        let bottom = CGDisplay::main().bounds().size.height - to.bottom();
        let size = NSSize::new(to.size.width, to.size.height);
        window.setFrame_display(NSRect::new(NSPoint::new(to.left(), bottom), size), true);
    }
}

/// Shows the window of the app with the title `title` above the other windows of the overlay. It
/// takes no keyboard, macOS does not animate it, and it shows also after the user hid pobrs.
pub(in crate::windows::overlay::input) fn show_window(title: &str) {
    if let Some(window) = own_window(title) {
        window.setAnimationBehavior(NSWindowAnimationBehavior::None);
        window.setCanHide(false);
        window.orderFrontRegardless();
    }
}

/// Hides the window of the app with the title `title`. macOS gives the keyboard back to the game,
/// which stays the active app.
pub(in crate::windows::overlay::input) fn hide_window(title: &str) {
    if let Some(window) = own_window(title) {
        window.setAnimationBehavior(NSWindowAnimationBehavior::None);
        window.orderOut(None);
    }
}

/// Lets the mouse through the window of the app with the title `title`.
pub(in crate::windows::overlay::input) fn pass_mouse(title: &str) {
    if let Some(window) = own_window(title) {
        window.setIgnoresMouseEvents(true);
    }
}

fn own_window(title: &str) -> Option<Retained<NSWindow>> {
    let windows = NSApplication::sharedApplication(MainThreadMarker::new()?).windows();
    windows
        .into_iter()
        .find(|window| window.title().to_string() == title)
}

/// The place on the screen of the largest window of the app that has the keyboard, in points from
/// the top left of the main display. The mouse events have the same unit. It includes the title bar
/// of a window that is not full screen.
pub(in crate::windows::overlay::input) fn frontmost_window() -> Option<Bounds<f64>> {
    let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    let app = i64::from(app.processIdentifier());
    let windows = create_window_list(
        kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements,
        kCGNullWindowID,
    )?;
    let windows = create_description_from_array(windows)?;
    let area = |window: &Bounds<f64>| window.size.width * window.size.height;
    windows
        .iter()
        .filter(|window| number(window, "kCGWindowOwnerPID") == Some(app))
        .filter_map(|window| window_bounds(&window))
        .max_by(|a, b| area(a).total_cmp(&area(b)))
}

type WindowInfo = CFDictionary<CFString, CFType>;

fn number(window: &WindowInfo, key: &'static str) -> Option<i64> {
    let value = window.find(CFString::from_static_string(key))?;
    value.downcast::<CFNumber>()?.to_i64()
}

fn window_bounds(window: &WindowInfo) -> Option<Bounds<f64>> {
    let value = window.find(CFString::from_static_string("kCGWindowBounds"))?;
    let rect = CGRect::from_dict_representation(&value.downcast::<CFDictionary>()?)?;
    Some(bounds_of(rect))
}

fn bounds_of(rect: CGRect) -> Bounds<f64> {
    Bounds {
        origin: point(rect.origin.x, rect.origin.y),
        size: size(rect.size.width, rect.size.height),
    }
}
