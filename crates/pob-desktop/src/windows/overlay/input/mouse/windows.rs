//! The mouse wheel on Windows: a hook that only listens.

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

use async_channel::Sender;
use gpui::{Bounds, Point, point, size};
use winsafe::prelude::Handle;
use winsafe::{
    CallNextHookEx, GetAsyncKeyState, GetMessage, HHOOK, HINSTANCE, HPROCESS, HWND, MSG, RECT, co,
};

use super::{WheelSteps, start_listener};
use crate::windows::overlay::input::InputEvent;

/// The time between two looks at the end of the watch.
const STOP_INTERVAL_MS: u32 = 100;

/// The wheel value of one step (`WHEEL_DELTA`).
const DELTA_PER_STEP: f64 = 120.0;

/// The watch of the hook thread.
struct HookState {
    events: Sender<InputEvent>,
    steps: WheelSteps,
}

thread_local! {
    static HOOK_STATE: RefCell<Option<HookState>> = const { RefCell::new(None) };
}

/// Listens to the mouse wheel until it drops.
pub(in crate::windows::overlay::input) struct MouseWatch {
    stopped: Arc<AtomicBool>,
}

impl MouseWatch {
    /// Starts to send each turn of the wheel with `Ctrl` to `events`. `None` when Windows refuses.
    pub(in crate::windows::overlay::input) fn start(events: Sender<InputEvent>) -> Option<Self> {
        let (stopped, ()) = start_listener(move |stopped, ready| listen(events, stopped, &ready))?;
        Some(Self { stopped })
    }
}

impl Drop for MouseWatch {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Relaxed);
    }
}

/// Hooks the mouse until `stopped`. Windows calls the hook while this thread waits for a message.
/// The mouse of the user waits for the hook, so no other work is on this thread.
fn listen(events: Sender<InputEvent>, stopped: &AtomicBool, ready: &mpsc::Sender<()>) {
    HOOK_STATE.set(Some(HookState {
        events,
        steps: WheelSteps::default(),
    }));
    // The timer ends the wait, so that the thread sees that the watch stopped.
    let Ok(timer) = HWND::NULL.SetTimer(0, STOP_INTERVAL_MS, None) else {
        return;
    };
    let module = HINSTANCE::GetModuleHandle(None).ok();
    let hook = HHOOK::SetWindowsHookEx(co::WH::MOUSE_LL, on_mouse, module.as_ref(), None);
    if let Ok(mut hook) = hook {
        let _ = ready.send(());
        let mut message = MSG::default();
        while !stopped.load(Ordering::Relaxed)
            && GetMessage(&mut message, None, 0, 0).unwrap_or(false)
        {}
        let _ = hook.UnhookWindowsHookEx();
    }
    let _ = HWND::NULL.KillTimer(timer);
}

/// Windows calls this function for each mouse event.
extern "system" fn on_mouse(code: i32, message: usize, data: isize) -> isize {
    let is_wheel = u32::try_from(message).is_ok_and(|message| message == co::WM::MOUSEWHEEL.raw());
    if code == 0 && is_wheel && GetAsyncKeyState(co::VK::CONTROL) {
        HOOK_STATE.with_borrow_mut(|state| {
            let Some(state) = state else {
                return;
            };
            if let Some((at, delta)) = wheel_data(data)
                && let Some(turn) = state.steps.add(delta / DELTA_PER_STEP)
            {
                let _ = state.events.try_send(InputEvent::Wheel { turn, at });
            }
        });
    }
    CallNextHookEx(code, message, data)
}

/// The cursor and the wheel value of the `MSLLHOOKSTRUCT` at the address `data`: `x`, `y`, and the
/// value in the high half of the third number. Windows copies the bytes and checks the address, so
/// that the read is safe.
fn wheel_data(data: isize) -> Option<(Point<f64>, f64)> {
    let mut bytes = [0; 12];
    let address = std::ptr::with_exposed_provenance_mut(data.cast_unsigned());
    let read = HPROCESS::GetCurrentProcess().ReadProcessMemory(address, &mut bytes);
    if read.ok()? != bytes.len() {
        return None;
    }
    let [x0, x1, x2, x3, y0, y1, y2, y3, _, _, d0, d1] = bytes;
    let x = i32::from_le_bytes([x0, x1, x2, x3]);
    let y = i32::from_le_bytes([y0, y1, y2, y3]);
    let delta = i16::from_le_bytes([d0, d1]);
    Some((point(x.into(), y.into()), delta.into()))
}

/// The place on the screen of the content of the window that has the keyboard, in pixels. The mouse
/// events have the same unit.
pub(in crate::windows::overlay::input) fn frontmost_window() -> Option<Bounds<f64>> {
    let window = HWND::GetForegroundWindow()?;
    let content = window.ClientToScreenRc(window.GetClientRect().ok()?).ok()?;
    let RECT {
        left,
        top,
        right,
        bottom,
    } = content;
    Some(Bounds {
        origin: point(left.into(), top.into()),
        size: size((right - left).into(), (bottom - top).into()),
    })
}

#[cfg(test)]
mod tests {
    use gpui::point;

    use super::wheel_data;

    #[test]
    fn the_wheel_data_comes_from_the_struct_of_the_hook() {
        // The high half of the third number is the turn. The low half has no meaning.
        let event: [i32; 3] = [-1500, 700, (-120 << 16) | 0x1234];
        let address = event.as_ptr().expose_provenance().cast_signed();
        assert_eq!(wheel_data(address), Some((point(-1500.0, 700.0), -120.0)));
        assert_eq!(wheel_data(0), None);
    }
}
