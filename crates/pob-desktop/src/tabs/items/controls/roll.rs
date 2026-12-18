//! Synchronizes roll controls with the display item without losing unreleased changes.

use gpui::{App, Entity};
use rubigo::Slider;

pub(super) fn sync<T: PartialEq>(
    slider: &Entity<Slider>,
    committed: &mut Option<(T, f64)>,
    target: T,
    value: f64,
    disabled: bool,
    cx: &mut App,
) {
    let next = Some((target, value));
    let changed = *committed != next;
    *committed = next;
    slider.update(cx, |slider, cx| {
        if changed || disabled {
            slider.set_value(value, cx);
        }
        slider.set_disabled(disabled, cx);
    });
}
