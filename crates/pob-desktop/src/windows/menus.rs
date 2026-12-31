//! The menu bar of the app. On macOS it has the standard App, File, Edit, View, and Window menus.
//! The app menu has About and, in a packaged app, the update items.

use gpui::{App, Menu, MenuItem};

use crate::actions::{
    GoBack, GoForward, MakeTextLarger, MakeTextSmaller, NewWindow, OpenBuildList, Quit,
    ResetTextSize, Save, SaveAs, SelectPage, ToggleAbout, ToggleSidebar,
};
use crate::rail::Page;

/// Sets the menus of the app and registers the app actions of their items.
pub fn init(cx: &mut App) {
    #[cfg(target_os = "macos")]
    macos::register_app_actions(cx);
    refresh(cx);
}

/// Sets the menus of the app again, after a change of the updates.
pub fn refresh(cx: &App) {
    cx.set_menus(menus(cx));
}

/// The menus of the menu bar.
#[must_use]
pub fn menus(cx: &App) -> Vec<Menu> {
    #[cfg(target_os = "macos")]
    {
        macos::menus(cx)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = cx;
        vec![
            Menu::new("pobrs").items([
                MenuItem::action("About pobrs", ToggleAbout),
                MenuItem::separator(),
                MenuItem::action("Quit pobrs", Quit),
            ]),
            file_menu(),
            Menu::new("View").items(view_items()),
        ]
    }
}

/// The items of the View menu: the pages, the sidebar, and the text size.
fn view_items() -> impl Iterator<Item = MenuItem> {
    Page::all()
        .enumerate()
        .map(|(position, page)| MenuItem::action(page.label(), SelectPage(position)))
        .chain([
            MenuItem::separator(),
            MenuItem::action("Back", GoBack),
            MenuItem::action("Forward", GoForward),
            MenuItem::separator(),
            MenuItem::action("Toggle Sidebar", ToggleSidebar),
            MenuItem::separator(),
            MenuItem::action("Make Text Larger", MakeTextLarger),
            MenuItem::action("Make Text Smaller", MakeTextSmaller),
            MenuItem::action("Reset Text Size", ResetTextSize),
        ])
}

/// The File menu: new window, the build list, and save.
fn file_menu() -> Menu {
    Menu::new("File").items([
        MenuItem::action("New Window", NewWindow),
        MenuItem::action("Open…", OpenBuildList),
        MenuItem::separator(),
        MenuItem::action("Save", Save),
        MenuItem::action("Save As…", SaveAs),
    ])
}

#[cfg(target_os = "macos")]
pub(crate) use macos::handle_window_actions;

#[cfg(target_os = "macos")]
mod macos {
    use gpui::{
        App, Context, Div, InteractiveElement, Menu, MenuItem, OsAction, Stateful, SystemMenuType,
    };
    use rubigo::controls::text_edit;

    use super::{Quit, ToggleAbout, file_menu, view_items};
    use crate::actions::{
        CheckForUpdates, CloseWindow, DownloadUpdate, Hide, HideOthers, MergeAllWindows, Minimize,
        MoveTabToNewWindow, OpenReleases, Redo, RestartToUpdate, ShowAll, ShowAllTabs, ShowNextTab,
        ShowPreviousTab, ToggleAutomaticUpdates, ToggleFullScreen, Undo, UpdateInProgress,
        ZoomWindow,
    };
    use crate::app::DesktopApp;
    use crate::windows::updates::{self, text::UpdateCommand};

    pub(super) fn register_app_actions(cx: &mut App) {
        cx.on_action(|_: &Hide, cx| cx.hide());
        cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
        cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
    }

    /// Handles the window items of the menus on the shell root of a window.
    pub(crate) fn handle_window_actions(
        root: Stateful<Div>,
        cx: &mut Context<DesktopApp>,
    ) -> Stateful<Div> {
        root.on_action(|_: &Minimize, window, _| window.minimize_window())
            .on_action(|_: &ZoomWindow, window, _| window.zoom_window())
            .on_action(|_: &ToggleFullScreen, window, _| window.toggle_fullscreen())
            .on_action(cx.listener(|app, _: &CloseWindow, window, cx| {
                app.request_close_window(window, cx);
            }))
    }

    /// The update items of the app menu: the item of the update state and the Automatic Updates
    /// check mark. A development build has none.
    fn update_items(cx: &App) -> Vec<MenuItem> {
        let Some(status) = updates::status(cx) else {
            return Vec::new();
        };
        let (label, command) = updates::text::menu_item(&status);
        let item = match command {
            UpdateCommand::Check => MenuItem::action(label, CheckForUpdates),
            UpdateCommand::Download => MenuItem::action(label, DownloadUpdate),
            UpdateCommand::OpenReleases => MenuItem::action(label, OpenReleases),
            UpdateCommand::Restart => MenuItem::action(label, RestartToUpdate),
            UpdateCommand::Wait => MenuItem::action(label, UpdateInProgress).disabled(true),
        };
        vec![
            item,
            MenuItem::action("Automatic Updates", ToggleAutomaticUpdates)
                .checked(updates::is_automatic(cx)),
        ]
    }

    /// The standard macOS menus. Undo and Redo edit the focused text field, or else the build. Cut,
    /// Copy, Paste, and Select All edit the focused text field.
    pub(super) fn menus(cx: &App) -> Vec<Menu> {
        let mut app_items = vec![MenuItem::action("About pobrs", ToggleAbout)];
        app_items.extend(update_items(cx));
        app_items.extend([
            MenuItem::separator(),
            MenuItem::os_submenu("Services", SystemMenuType::Services),
            MenuItem::separator(),
            MenuItem::action("Hide pobrs", Hide),
            MenuItem::action("Hide Others", HideOthers),
            MenuItem::action("Show All", ShowAll),
            MenuItem::separator(),
            MenuItem::action("Quit pobrs", Quit),
        ]);
        vec![
            Menu::new("pobrs").items(app_items),
            file_menu(),
            Menu::new("Edit").items([
                MenuItem::os_action("Undo", Undo, OsAction::Undo),
                MenuItem::os_action("Redo", Redo, OsAction::Redo),
                MenuItem::separator(),
                MenuItem::os_action("Cut", text_edit::Cut, OsAction::Cut),
                MenuItem::os_action("Copy", text_edit::Copy, OsAction::Copy),
                MenuItem::os_action("Paste", text_edit::Paste, OsAction::Paste),
                MenuItem::os_action("Select All", text_edit::SelectAll, OsAction::SelectAll),
            ]),
            Menu::new("View").items(view_items().chain([
                MenuItem::separator(),
                MenuItem::action("Enter Full Screen", ToggleFullScreen),
            ])),
            Menu::new("Window").items([
                MenuItem::action("Minimize", Minimize),
                MenuItem::action("Zoom", ZoomWindow),
                MenuItem::action("Close Window", CloseWindow),
                MenuItem::separator(),
                MenuItem::action("Show Next Tab", ShowNextTab),
                MenuItem::action("Show Previous Tab", ShowPreviousTab),
                MenuItem::action("Merge All Windows", MergeAllWindows),
                MenuItem::action("Move Tab to New Window", MoveTabToNewWindow),
                MenuItem::action("Show All Tabs", ShowAllTabs),
            ]),
        ]
    }
}
