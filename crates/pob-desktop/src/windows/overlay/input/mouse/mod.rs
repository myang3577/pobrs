//! The turns of the mouse wheel while the user holds `Ctrl`, and the presses of the mouse buttons
//! while a card is open. The overlay only listens, and changes nothing for the other apps.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
mod macos_clicks;
#[cfg(target_os = "windows")]
mod windows;

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc;
use std::thread;

#[cfg(target_os = "macos")]
pub(super) use macos::MouseWatch;
#[cfg(target_os = "macos")]
pub(super) use macos_clicks::ClickWatch;
#[cfg(target_os = "windows")]
pub(super) use windows::{ClickWatch, MouseWatch};

/// Runs `listen` on a thread of its own. `listen` sends a value when it listens to the mouse, and
/// ends when the flag is on. Returns the flag and the value, or `None` when the system refuses.
fn start_listener<T: Send + 'static>(
    listen: impl FnOnce(&AtomicBool, mpsc::Sender<T>) + Send + 'static,
) -> Option<(Arc<AtomicBool>, T)> {
    let stopped = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&stopped);
    let (ready, started) = mpsc::channel();
    thread::Builder::new()
        .name("overlay-mouse".to_owned())
        .spawn(move || listen(&flag, ready))
        .ok()?;
    Some((stopped, started.recv().ok()?))
}

/// The direction of a turn of the mouse wheel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WheelTurn {
    /// Away from the user.
    Up,
    /// Toward the user.
    Down,
}

/// Counts the steps of the wheel. Some wheels and trackpads report many small parts of a step.
#[derive(Debug, Default)]
struct WheelSteps {
    /// The part of a step that the user turned. It is more than 0 for up.
    part: f64,
}

impl WheelSteps {
    /// Adds `part` of a step. Returns a turn when a step is complete, and at most one turn.
    fn add(&mut self, part: f64) -> Option<WheelTurn> {
        if self.part * part < 0.0 {
            self.part = 0.0;
        }
        self.part += part;
        if self.part.abs() < 1.0 {
            return None;
        }
        let turn = if self.part > 0.0 {
            WheelTurn::Up
        } else {
            WheelTurn::Down
        };
        self.part = 0.0;
        Some(turn)
    }
}

#[cfg(test)]
mod tests {
    use super::{WheelSteps, WheelTurn};

    fn turns(parts: &[f64]) -> Vec<Option<WheelTurn>> {
        let mut steps = WheelSteps::default();
        parts.iter().map(|part| steps.add(*part)).collect()
    }

    #[test]
    fn each_step_of_a_wheel_is_one_turn() {
        assert_eq!(
            turns(&[1.0, 1.0, -1.0, 3.0]),
            [
                Some(WheelTurn::Up),
                Some(WheelTurn::Up),
                Some(WheelTurn::Down),
                Some(WheelTurn::Up)
            ]
        );
    }

    #[test]
    fn small_parts_become_one_turn() {
        assert_eq!(
            turns(&[0.5, 0.25, 0.25, 0.5]),
            [None, None, Some(WheelTurn::Up), None]
        );
    }

    #[test]
    fn a_new_direction_starts_a_new_step() {
        assert_eq!(
            turns(&[0.75, -0.5, -0.5]),
            [None, None, Some(WheelTurn::Down)]
        );
    }
}
