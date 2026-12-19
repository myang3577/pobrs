//! Keyboard bindings and window action handlers for macOS native tabs.

#[cfg(test)]
mod tests;

use gpui::{App, Div, InteractiveElement, KeyBinding, Stateful, SystemWindowTabController};

use super::window_tabs::sync_tab_group;
use crate::actions::{
    MergeAllWindows, MoveTabToNewWindow, ShowAllTabs, ShowNextTab, ShowPreviousTab,
};

pub(crate) fn bind_keys(cx: &mut App) {
    // GPUI reports Shift with punctuation as the resulting character on macOS.
    cx.bind_keys([
        KeyBinding::new("ctrl-tab", ShowNextTab, None),
        KeyBinding::new("cmd-}", ShowNextTab, None),
        KeyBinding::new("ctrl-shift-tab", ShowPreviousTab, None),
        KeyBinding::new("cmd-{", ShowPreviousTab, None),
        KeyBinding::new("cmd-|", ShowAllTabs, None),
    ]);
}

pub(crate) fn handle_actions(root: Stateful<Div>) -> Stateful<Div> {
    // The controller switches the tabs: the native tab selectors only call back into GPUI.
    root.on_action(|_: &ShowNextTab, window, cx| {
        sync_tab_group(window, cx);
        let id = window.window_handle().window_id();
        cx.defer(move |cx| SystemWindowTabController::select_next_tab(cx, id));
    })
    .on_action(|_: &ShowPreviousTab, window, cx| {
        sync_tab_group(window, cx);
        let id = window.window_handle().window_id();
        cx.defer(move |cx| SystemWindowTabController::select_previous_tab(cx, id));
    })
    .on_action(|_: &MergeAllWindows, window, _| window.merge_all_windows())
    .on_action(|_: &MoveTabToNewWindow, window, _| window.move_tab_to_new_window())
    .on_action(|_: &ShowAllTabs, window, _| window.toggle_window_tab_overview())
}
