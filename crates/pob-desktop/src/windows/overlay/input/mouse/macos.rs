//! The mouse on macOS: an event tap that only listens. It works with the Accessibility
//! permission that the overlay needs to send keys.

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use async_channel::Sender;
use core_foundation::runloop::CFRunLoop;
use core_graphics::event::{
    CGEvent, CGEventFlags, CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement,
    CGEventType, CallbackResult, EventField,
};
use gpui::{Point, point};

use super::{WheelSteps, start_listener};
use crate::windows::overlay::input::InputEvent;

/// The points of a trackpad or a smooth wheel that are one step.
const POINTS_PER_STEP: f64 = 40.0;

/// Listens to the mouse until it drops.
pub(in crate::windows::overlay::input) struct MouseWatch {
    run_loop: CFRunLoop,
    stopped: Arc<AtomicBool>,
}

impl MouseWatch {
    /// Starts to send what the user does to `events`. `None` when macOS refuses.
    pub(in crate::windows::overlay::input) fn start(events: Sender<InputEvent>) -> Option<Self> {
        let (stopped, run_loop) = start_listener(move |stopped, ready| {
            let steps = RefCell::new(WheelSteps::default());
            let _ = CGEventTap::with_enabled(
                CGEventTapLocation::Session,
                CGEventTapPlacement::HeadInsertEventTap,
                CGEventTapOptions::ListenOnly,
                vec![
                    CGEventType::ScrollWheel,
                    CGEventType::LeftMouseDown,
                    CGEventType::RightMouseDown,
                ],
                |_, kind, event| {
                    if stopped.load(Ordering::Relaxed) {
                        // The watch stopped before the run loop started.
                        CFRunLoop::get_current().stop();
                    } else if let Some(event) = input_event(kind, event, &mut steps.borrow_mut()) {
                        let _ = events.try_send(event);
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

fn input_event(kind: CGEventType, event: &CGEvent, steps: &mut WheelSteps) -> Option<InputEvent> {
    let at = event.location();
    let at = point(at.x, at.y);
    if matches!(kind, CGEventType::ScrollWheel) {
        wheel_turn(event, at, steps)
    } else {
        Some(InputEvent::Click { at })
    }
}

fn wheel_turn(event: &CGEvent, at: Point<f64>, steps: &mut WheelSteps) -> Option<InputEvent> {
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
    Some(InputEvent::Wheel { turn, at })
}
