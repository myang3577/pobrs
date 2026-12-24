//! The zoom of all windows, with the keys of a browser. The settings of the user folder keep it.

use gpui::App;
use rubigo::Toasts;
use rubigo::zoom::{self, ZoomHandle};

use super::{WindowSessions, toast_window};
use crate::actions::{MakeTextLarger, MakeTextSmaller, ResetTextSize};

/// The scale of the default size. The design has its lengths at scale 1, where long lists of
/// numbers are small to read.
const DEFAULT_SCALE: f32 = 1.1;
const DEFAULT_PERCENT: u16 = 100;
/// The sizes that the keys step through, in percent of the default size.
const STEPS: [u16; 7] = [70, 80, 90, DEFAULT_PERCENT, 110, 125, 150];

/// Connects the app to its zoomed platform, at the default size.
pub fn init(handle: ZoomHandle, cx: &mut App) {
    zoom::init(handle, cx);
    show(DEFAULT_PERCENT, cx);
}

/// Registers the zoom actions and shows the zoom of the settings.
pub(super) fn start(cx: &mut App) {
    cx.on_action(|_: &MakeTextLarger, cx| step(larger, cx));
    cx.on_action(|_: &MakeTextSmaller, cx| step(smaller, cx));
    cx.on_action(|_: &ResetTextSize, cx| step(|_| DEFAULT_PERCENT, cx));
    apply(cx);
}

/// Shows the zoom of the settings in all windows.
pub(super) fn apply(cx: &mut App) {
    let percent = cx.global::<WindowSessions>().sessions.zoom_percent();
    show(in_steps(percent), cx);
}

fn step(next: impl Fn(u16) -> u16, cx: &mut App) {
    let sessions = &cx.global::<WindowSessions>().sessions;
    let percent = in_steps(sessions.zoom_percent());
    let written = sessions.set_zoom_percent(next(percent));
    apply(cx);
    if let Err(err) = written
        && let Some(window) = toast_window(cx)
    {
        Toasts::add(window, format!("Couldn't save the text size\n{err}"), cx);
    }
}

fn show(percent: u16, cx: &mut App) {
    zoom::set(DEFAULT_SCALE * f32::from(percent) / 100., cx);
}

/// `percent` between the smallest and the largest step. The user can write any number in the
/// settings file.
fn in_steps(percent: u16) -> u16 {
    percent.clamp(STEPS[0], STEPS[STEPS.len() - 1])
}

/// The next step over `percent`, or the largest.
fn larger(percent: u16) -> u16 {
    let next = STEPS.into_iter().find(|step| *step > percent);
    next.unwrap_or(STEPS[STEPS.len() - 1])
}

/// The next step under `percent`, or the smallest.
fn smaller(percent: u16) -> u16 {
    let next = STEPS.into_iter().rev().find(|step| *step < percent);
    next.unwrap_or(STEPS[0])
}

#[cfg(test)]
mod tests {
    use super::{in_steps, larger, smaller};

    #[test]
    fn the_steps_stop_at_the_ends() {
        assert_eq!([larger(100), larger(110), larger(150)], [110, 125, 150]);
        assert_eq!([smaller(100), smaller(80), smaller(70)], [90, 70, 70]);
    }

    #[test]
    fn a_number_between_two_steps_goes_to_the_next_step() {
        assert_eq!([larger(103), smaller(103)], [110, 100]);
    }

    #[test]
    fn a_number_outside_the_steps_counts_as_the_nearest_step() {
        assert_eq!([in_steps(5), in_steps(103), in_steps(900)], [70, 103, 150]);
    }
}
