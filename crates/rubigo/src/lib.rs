//! Theme and controls for GPUI applications.
//!
//! Call [`init`] at application startup to register Geist and install the Hairline theme.
//! Run `cargo run -p rubigo --example gallery` to view and interact with the controls.

pub mod controls;
pub mod theme;

pub use controls::{
    Button, Checkbox, Label, SectionHeader, Tab, Tabs, Tooltip, scroll_x, scroll_y,
};
pub use theme::{FontRegistrationError, Theme, init};
