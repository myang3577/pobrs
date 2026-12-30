//! Windows: many windows in one process, the window tab bar, native window tabs, the
//! settings that a window keeps, and the macOS menus.

mod lifecycle;
#[cfg(target_os = "macos")]
mod menus;
#[cfg(target_os = "macos")]
mod native_tabs;
mod nested_dialogs;
mod settings;
mod tab_bar;
