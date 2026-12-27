//! Theme and controls for GPUI applications.
//!
//! Call [`init`] at application startup to register the fonts, install the Splits theme, and bind
//! the control keys.
//! Run `cargo run -p rubigo --example gallery` to view and interact with the controls.

pub mod controls;
mod icon;
pub mod layers;
pub mod theme;
pub mod zoom;

pub use controls::{
    Button, Checkbox, Chip, ColorSpan, ContextMenu, FocusNext, FocusPrevious, FocusableRow, Label,
    List, ListEvent, ListRowState, Menu, MenuAction, MenuItem, Modal, NumberField,
    NumberFieldEvent, OpenContextMenu, OptionIcon, Panel, ProgressBar, ScrollArea, ScrollAxes,
    ScrollAxis, ScrollKeys, Scrollbar, ScrollbarHandle, SectionHeader, Select, SelectEntry,
    SelectEvent, SelectOption, SelectPlacement, Slider, SliderEvent, Tab, Tabs, TextArea,
    TextAreaEvent, TextInput, TextInputEvent, TextTooltip, ToastAction, ToastId, ToastStack,
    Toasts, Tooltip, focus_ring, outline, scroll_x, scroll_y,
};
pub use icon::{Icon, IconName};
pub use theme::{FontRegistrationError, Theme, init};
