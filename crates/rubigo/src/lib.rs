//! Theme and controls for GPUI applications.
//!
//! Call [`init`] at application startup to register Geist, install the Hairline theme, and bind
//! the control keys.
//! Run `cargo run -p rubigo --example gallery` to view and interact with the controls.

pub mod controls;
pub mod layers;
pub mod theme;

pub use controls::{
    Button, Checkbox, ColorSpan, ContextMenu, FocusNext, FocusPrevious, Label, List, ListEvent,
    ListRowState, Menu, MenuAction, MenuItem, Modal, NumberField, NumberFieldEvent, ScrollArea,
    ScrollAxes, ScrollAxis, ScrollKeys, ScrollPageDown, ScrollPageUp, ScrollToBottom, ScrollToTop,
    Scrollbar, ScrollbarHandle, SectionHeader, Select, SelectEntry, SelectEvent, SelectOption,
    SelectPlacement, Slider, SliderEvent, Tab, Tabs, TextArea, TextAreaEvent, TextInput,
    TextInputEvent, TextTooltip, ToastId, ToastStack, Toasts, Tooltip, focus_ring, scroll_x,
    scroll_y,
};
pub use theme::{FontRegistrationError, Theme, init};
