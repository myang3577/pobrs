//! The tab bar of a window in a native tab group. GPUI hides the macOS tab bar, so the app draws
//! the tabs that `SystemWindowTabController` records.

use gpui::{
    AnyWindowHandle, App, Context, IntoElement, Render, Subscription, SystemWindowTab,
    SystemWindowTabController, Window, WindowId, div, prelude::*,
};
use rubigo::{Tab, Tabs, Theme};

use crate::app::DesktopApp;

/// One tab for each window of the tab group of the window. It shows when the group has more
/// than one tab, or when the tab bar is visible for one tab.
pub(crate) struct WindowTabBar {
    _tabs_changed: Subscription,
}

impl WindowTabBar {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let tabs_changed =
            cx.observe_global_in::<SystemWindowTabController>(window, |_, window, cx| {
                sync_tab_group(window, cx);
                cx.notify();
            });
        Self {
            _tabs_changed: tabs_changed,
        }
    }
}

impl Render for WindowTabBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let current = window.window_handle();
        let controller = cx.global::<SystemWindowTabController>();
        let tabs = controller.tabs(current.window_id()).cloned();
        let tabs = tabs
            .unwrap_or_else(|| vec![SystemWindowTab::new(window.window_title().into(), current)]);
        if tabs.len() < 2 && !controller.is_visible() {
            return div().into_any_element();
        }
        let theme = Theme::get(cx);
        Tabs::new("window-tabs")
            .w_full()
            .bg(theme.colors.surface)
            .children(
                tabs.into_iter()
                    .map(|tab| window_tab(tab, current.window_id())),
            )
            .into_any_element()
    }
}

fn window_tab(tab: SystemWindowTab, current: WindowId) -> Tab {
    let handle = tab.handle;
    Tab::new(format!("window-tab-{}", tab.id.as_u64()), tab.title)
        .selected(tab.id == current)
        .flex_1()
        .min_w_0()
        .truncate()
        .on_click(move |_, _, cx| cx.defer(move |cx| activate(handle, cx)))
        .on_close(move |_, _, cx| cx.defer(move |cx| close(handle, cx)))
}

fn activate(handle: AnyWindowHandle, cx: &mut App) {
    let _ = handle.update(cx, |_, window, _| window.activate_window());
}

fn close(handle: AnyWindowHandle, cx: &mut App) {
    if let Some(handle) = handle.downcast::<DesktopApp>() {
        let _ = handle.update(cx, DesktopApp::request_close_window);
    }
}

/// Records the native tab group of `window` when GPUI did not. For example, GPUI does not record
/// a window that was alone, so it misses a merge of two lone windows.
pub(crate) fn sync_tab_group(window: &Window, cx: &mut App) {
    let Some(tabs) = window.tabbed_windows() else {
        return;
    };
    let controller = cx.global::<SystemWindowTabController>();
    let recorded = controller.tabs(window.window_handle().window_id());
    let in_sync = recorded.is_some_and(|recorded| {
        recorded.len() == tabs.len()
            && recorded
                .iter()
                .all(|tab| tabs.iter().any(|native| native.id == tab.id))
    });
    // Each change of the controller notifies its observers, so change it only when it differs.
    if !in_sync {
        SystemWindowTabController::sync_tab_group(cx, tabs);
    }
}
