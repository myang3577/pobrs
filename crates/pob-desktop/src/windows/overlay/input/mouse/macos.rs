//! The mouse wheel on macOS: an event tap that only listens. It works with the Accessibility
//! permission that the overlay needs to send keys.

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use async_channel::Sender;
use core_foundation::base::CFType;
use core_foundation::dictionary::CFDictionary;
use core_foundation::number::CFNumber;
use core_foundation::runloop::CFRunLoop;
use core_foundation::string::CFString;
use core_graphics::event::{
    CGEvent, CGEventFlags, CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement,
    CGEventType, CallbackResult, EventField,
};
use core_graphics::geometry::CGRect;
use core_graphics::window::{
    create_description_from_array, create_window_list, kCGNullWindowID,
    kCGWindowListExcludeDesktopElements, kCGWindowListOptionOnScreenOnly,
};
use gpui::{Bounds, Point, point, size};
use objc2_app_kit::NSWorkspace;

use super::{WheelSteps, start_listener};
use crate::windows::overlay::input::InputEvent;

/// The points of a trackpad or a smooth wheel that are one step.
const POINTS_PER_STEP: f64 = 40.0;

/// Listens to the mouse wheel until it drops.
pub(in crate::windows::overlay::input) struct MouseWatch {
    run_loop: CFRunLoop,
    stopped: Arc<AtomicBool>,
}

impl MouseWatch {
    /// Starts to send each turn of the wheel with `Ctrl` to `events`. `None` when macOS refuses.
    pub(in crate::windows::overlay::input) fn start(events: Sender<InputEvent>) -> Option<Self> {
        let (stopped, run_loop) = start_listener(move |stopped, ready| {
            let steps = RefCell::new(WheelSteps::default());
            let _ = CGEventTap::with_enabled(
                CGEventTapLocation::Session,
                CGEventTapPlacement::HeadInsertEventTap,
                CGEventTapOptions::ListenOnly,
                vec![CGEventType::ScrollWheel],
                |_, _, event| {
                    if stopped.load(Ordering::Relaxed) {
                        // The watch stopped before the run loop started.
                        CFRunLoop::get_current().stop();
                    } else if let Some(turn) = wheel_turn(event, &mut steps.borrow_mut()) {
                        let _ = events.try_send(turn);
                    }
                    CallbackResult::Keep
                },
                move || {
                    let _ = ready.send(CFRunLoop::get_current());
                    CFRunLoop::run_current();
                },
            );
        })?;
        Some(Self { run_loop, stopped })
    }
}

impl Drop for MouseWatch {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Relaxed);
        self.run_loop.stop();
    }
}

fn wheel_turn(event: &CGEvent, steps: &mut WheelSteps) -> Option<InputEvent> {
    if !event.get_flags().contains(CGEventFlags::CGEventFlagControl) {
        return None;
    }
    let smooth = event.get_integer_value_field(EventField::SCROLL_WHEEL_EVENT_IS_CONTINUOUS) != 0;
    let part = if smooth {
        event.get_double_value_field(EventField::SCROLL_WHEEL_EVENT_POINT_DELTA_AXIS_1)
            / POINTS_PER_STEP
    } else {
        // macOS makes the number of lines larger when the user turns the wheel fast.
        let lines = event.get_integer_value_field(EventField::SCROLL_WHEEL_EVENT_DELTA_AXIS_1);
        i32::try_from(lines.signum()).unwrap_or_default().into()
    };
    let turn = steps.add(part)?;
    let at = event.location();
    Some(InputEvent::Wheel {
        turn,
        at: point(at.x, at.y),
    })
}

/// The place on the screen of the largest window of the app that has the keyboard, in points from
/// the top left of the main display. The mouse events have the same unit.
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
    Some(Bounds {
        origin: Point::new(rect.origin.x, rect.origin.y),
        size: size(rect.size.width, rect.size.height),
    })
}
