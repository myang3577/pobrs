//! The presses of the mouse buttons on macOS: an event monitor that needs no permission, because
//! the card that asks for the permission also closes at a click outside it.

use std::cell::Cell;
use std::ptr::NonNull;
use std::rc::Rc;

use async_channel::Sender;
use block2::RcBlock;
use objc2_app_kit::{NSEvent, NSEventMask};

use crate::windows::overlay::input::{InputEvent, screen};

/// Reports the presses in the windows of the other apps while it is on.
#[derive(Default)]
pub(in crate::windows::overlay::input) struct ClickWatch {
    is_on: Rc<Cell<bool>>,
    has_monitor: Cell<bool>,
}

impl ClickWatch {
    /// Starts or stops to send the presses to `events`. A monitor cannot go away without `unsafe`
    /// code, so the first start adds the only one of the process.
    pub(in crate::windows::overlay::input) fn turn(&self, on: bool, events: &Sender<InputEvent>) {
        self.is_on.set(on);
        if !on || self.has_monitor.replace(true) {
            return;
        }
        let is_on = Rc::clone(&self.is_on);
        let events = events.clone();
        let handler = RcBlock::new(move |_: NonNull<NSEvent>| {
            if is_on.get()
                && let Some(at) = screen::cursor()
            {
                let _ = events.try_send(InputEvent::Click { at });
            }
        });
        let presses = NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown;
        // AppKit keeps the monitor, also without the returned object.
        let _ = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(presses, &handler);
    }
}
