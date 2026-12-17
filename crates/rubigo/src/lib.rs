//! Theme and controls for GPUI applications.
//!
//! Call [`init`] at application startup to register Geist, install the Hairline theme, and bind
//! the control keys.
//! Run `cargo run -p rubigo --example gallery` to view and interact with the controls.

pub mod controls;
pub mod theme;

pub use controls::{
    Button, Checkbox, FocusNext, FocusPrevious, Label, NumberField, NumberFieldEvent,
    SectionHeader, Tab, Tabs, TextInput, TextInputEvent, Tooltip, scroll_x, scroll_y,
};
pub use theme::{FontRegistrationError, Theme, init};
