//! Shared text editing primitives and the [`TextInput`] and [`TextArea`] controls.

mod a11y;
mod area;
mod blink;
mod buffer;
mod control;
mod field_line;
mod history;
mod ime;
mod input;
pub(super) mod keys;
mod offsets;
mod primary;
mod surface;

pub use area::{ColorSpan, TextArea, TextAreaEvent};
pub use input::{TextInput, TextInputEvent};
pub(super) use keys::bind_keys;

use gpui::{Context, SharedString};

/// Store `text` in `slot` and redraw the view when it changed.
fn replace_text<V: 'static>(slot: &mut SharedString, text: SharedString, cx: &mut Context<V>) {
    if *slot != text {
        *slot = text;
        cx.notify();
    }
}
