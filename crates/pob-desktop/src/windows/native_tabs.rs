//! Keyboard bindings and window action handlers for macOS native tabs.

#[cfg(test)]
mod tests;

use gpui::{App, Div, InteractiveElement, KeyBinding, Stateful, SystemWindowTabController, Window};

use super::window_tabs::{activate, sync_tab_group};
use crate::actions::{
    MergeAllWindows, MoveTabToNewWindow, SelectLastWindowTab, SelectWindowTab1, SelectWindowTab2,
    SelectWindowTab3, SelectWindowTab4, SelectWindowTab5, SelectWindowTab6, SelectWindowTab7,
    SelectWindowTab8, ShowAllTabs, ShowNextTab, ShowPreviousTab,
};

pub(crate) fn bind_keys(cx: &mut App) {
    // GPUI reports Shift with punctuation as the resulting character on macOS.
    cx.bind_keys([
        KeyBinding::new("ctrl-tab", ShowNextTab, None),
        KeyBinding::new("cmd-}", ShowNextTab, None),
        KeyBinding::new("ctrl-shift-tab", ShowPreviousTab, None),
        KeyBinding::new("cmd-{", ShowPreviousTab, None),
        KeyBinding::new("cmd-|", ShowAllTabs, None),
        KeyBinding::new("cmd-1", SelectWindowTab1, None),
        KeyBinding::new("cmd-2", SelectWindowTab2, None),
        KeyBinding::new("cmd-3", SelectWindowTab3, None),
        KeyBinding::new("cmd-4", SelectWindowTab4, None),
        KeyBinding::new("cmd-5", SelectWindowTab5, None),
        KeyBinding::new("cmd-6", SelectWindowTab6, None),
        KeyBinding::new("cmd-7", SelectWindowTab7, None),
        KeyBinding::new("cmd-8", SelectWindowTab8, None),
        KeyBinding::new("cmd-9", SelectLastWindowTab, None),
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
    .on_action(|_: &SelectWindowTab1, window, cx| select_tab(window, cx, |_| 0))
    .on_action(|_: &SelectWindowTab2, window, cx| select_tab(window, cx, |_| 1))
    .on_action(|_: &SelectWindowTab3, window, cx| select_tab(window, cx, |_| 2))
    .on_action(|_: &SelectWindowTab4, window, cx| select_tab(window, cx, |_| 3))
    .on_action(|_: &SelectWindowTab5, window, cx| select_tab(window, cx, |_| 4))
    .on_action(|_: &SelectWindowTab6, window, cx| select_tab(window, cx, |_| 5))
    .on_action(|_: &SelectWindowTab7, window, cx| select_tab(window, cx, |_| 6))
    .on_action(|_: &SelectWindowTab8, window, cx| select_tab(window, cx, |_| 7))
    .on_action(|_: &SelectLastWindowTab, window, cx| {
        select_tab(window, cx, |count| count.saturating_sub(1));
    })
    .on_action(|_: &MergeAllWindows, window, _| window.merge_all_windows())
    .on_action(|_: &MoveTabToNewWindow, window, _| window.move_tab_to_new_window())
    .on_action(|_: &ShowAllTabs, window, _| window.toggle_window_tab_overview())
}

/// Activates the tab at the index that `index` gives for the tab count of the tab group of
/// `window`. An index past the last tab, or a window that is alone, does nothing.
fn select_tab(window: &Window, cx: &mut App, index: impl FnOnce(usize) -> usize) {
    sync_tab_group(window, cx);
    let id = window.window_handle().window_id();
    let Some(tabs) = cx.global::<SystemWindowTabController>().tabs(id) else {
        return;
    };
    let Some(tab) = tabs.get(index(tabs.len())) else {
        return;
    };
    let handle = tab.handle;
    cx.defer(move |cx| activate(handle, cx));
}
