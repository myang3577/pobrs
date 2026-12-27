//! The mouse on Windows: a hook that only listens.

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

use async_channel::Sender;
use gpui::{Point, point};
use winsafe::prelude::Handle;
use winsafe::{
    CallNextHookEx, GetAsyncKeyState, GetMessage, HHOOK, HINSTANCE, HPROCESS, HWND, MSG, co,
};

use super::{WheelSteps, start_listener};
use crate::windows::overlay::input::InputEvent;

/// The time between two looks at the end of the watch.
const STOP_INTERVAL_MS: u32 = 100;

/// The wheel value of one step (`WHEEL_DELTA`).
const DELTA_PER_STEP: f64 = 120.0;

/// Whether the hook reports the presses of the mouse buttons.
static REPORTS_CLICKS: AtomicBool = AtomicBool::new(false);

/// Reports the presses of the mouse buttons while it is on. The hook of [`MouseWatch`] sees them.
#[derive(Default)]
pub(in crate::windows::overlay::input) struct ClickWatch {}

impl ClickWatch {
    /// Starts or stops to send the presses.
    #[expect(
        clippy::unused_self,
        reason = "the watch of macOS has a state with the same methods"
    )]
    pub(in crate::windows::overlay::input) fn turn(&self, on: bool, _: &Sender<InputEvent>) {
        REPORTS_CLICKS.store(on, Ordering::Relaxed);
    }
}

/// The watch of the hook thread.
struct HookState {
    events: Sender<InputEvent>,
    steps: WheelSteps,
}

thread_local! {
    static HOOK_STATE: RefCell<Option<HookState>> = const { RefCell::new(None) };
}

/// Listens to the mouse until it drops.
pub(in crate::windows::overlay::input) struct MouseWatch {
    stopped: Arc<AtomicBool>,
}

impl MouseWatch {
    /// Starts to send what the user does to `events`. `None` when Windows refuses.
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
    if code == 0 {
        HOOK_STATE.with_borrow_mut(|state| {
            if let Some(state) = state
                && let Some(event) = input_event(message, data, &mut state.steps)
            {
                let _ = state.events.try_send(event);
            }
        });
    }
    CallNextHookEx(code, message, data)
}

fn input_event(message: usize, data: isize, steps: &mut WheelSteps) -> Option<InputEvent> {
    let is = |known: co::WM| u32::try_from(message).is_ok_and(|message| message == known.raw());
    if is(co::WM::LBUTTONDOWN) || is(co::WM::RBUTTONDOWN) {
        if !REPORTS_CLICKS.load(Ordering::Relaxed) {
            return None;
        }
        let (at, _) = mouse_data(data)?;
        return Some(InputEvent::Click { at });
    }
    if !is(co::WM::MOUSEWHEEL) || !GetAsyncKeyState(co::VK::CONTROL) {
        return None;
    }
    let (at, delta) = mouse_data(data)?;
    let turn = steps.add(delta / DELTA_PER_STEP)?;
    Some(InputEvent::Wheel { turn, at })
}

/// The cursor and the wheel value of the `MSLLHOOKSTRUCT` at the address `data`: `x`, `y`, and the
/// value in the high half of the third number. Windows copies the bytes and checks the address, so
/// that the read is safe.
fn mouse_data(data: isize) -> Option<(Point<f64>, f64)> {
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

#[cfg(test)]
mod tests {
    use gpui::point;

    use super::mouse_data;

    #[test]
    fn the_wheel_data_comes_from_the_struct_of_the_hook() {
        // The high half of the third number is the turn. The low half has no meaning.
        let event: [i32; 3] = [-1500, 700, (-120 << 16) | 0x1234];
        let address = event.as_ptr().expose_provenance().cast_signed();
        assert_eq!(mouse_data(address), Some((point(-1500.0, 700.0), -120.0)));
        assert_eq!(mouse_data(0), None);
    }
}
