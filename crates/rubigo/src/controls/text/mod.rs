//! Shared text editing primitives and the [`TextInput`] and [`TextArea`] controls.

mod area;
mod blink;
mod buffer;
mod control;
mod field_line;
mod history;
mod ime;
mod input;
mod keys;
mod offsets;
mod surface;

pub use area::{ColorSpan, TextArea, TextAreaEvent};
pub use input::{TextInput, TextInputEvent};
pub(super) use keys::bind_keys;
