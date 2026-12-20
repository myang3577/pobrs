//! Context menus of the `Saved builds` list: build rows, folder rows, and empty space.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Context, Div, Pixels, Stateful, Styled, WeakEntity, Window, prelude::*,
};
use pob_build::SavedKind;
use rubigo::{IconName, MenuItem};

use super::rules::SelectedRow;
use super::{BuildsModal, BuildsModalEvent, DialogBanner};
use crate::widgets::context_menu::{
    copy_entry, danger_entry, delete_key, duplicate_entry, join_groups, mod_key, object_menu,
    view_entry,
};

/// Callback returning the context menu entries of a build or folder row.
pub(crate) type BuildRowMenuCallback =
    Rc<dyn Fn(SelectedRow, &mut Window, &mut App) -> Vec<MenuItem>>;

/// Callback returning the context menu entries of empty space in the build list.
pub(crate) type BuildEmptyMenuCallback = Rc<dyn Fn(&mut Window, &mut App) -> Vec<MenuItem>>;

/// Context menu builders for rows and empty space in the build list.
pub(crate) struct BuildListMenus {
    pub(crate) row: BuildRowMenuCallback,
    pub(crate) empty: BuildEmptyMenuCallback,
}

/// Wraps a build or folder row with its right-click context menu when `menus` is present.
pub(super) fn wrap_row_menu(
    index: usize,
    sel: SelectedRow,
    row_el: Stateful<Div>,
    menus: Option<&BuildListMenus>,
) -> AnyElement {
    let Some(menus) = menus else {
        return row_el.into_any_element();
    };
    let build = Rc::clone(&menus.row);
    object_menu(("builds-row-menu", index), row_el, move |window, cx| {
        build(sel.clone(), window, cx)
    })
    .w_full()
    .into_any_element()
}

/// Wraps the build list container so right-clicking empty space opens the empty-space menu and
/// `Shift+F10` / Menu key opens the selected row's menu (or the empty-space menu when none is
/// selected).
pub(super) fn wrap_list_menu(
    list: Stateful<Div>,
    selected: Option<SelectedRow>,
    selected_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    menus: Option<&BuildListMenus>,
) -> AnyElement {
    let Some(menus) = menus else {
        return list.into_any_element();
    };
    let empty_click = Rc::clone(&menus.empty);
    let empty_key = Rc::clone(&menus.empty);
    let row_key = Rc::clone(&menus.row);
    object_menu("builds-list-menu", list, move |window, cx| {
        empty_click(window, cx)
    })
    .on_keyboard(move |window, cx| match &selected {
        Some(row) => (selected_bounds.get(), row_key(row.clone(), window, cx)),
        None => (None, empty_key(window, cx)),
    })
    .w_full()
    .into_any_element()
}

/// Label of the menu entry that reveals a saved build or folder in the system file manager.
#[must_use]
pub const fn reveal_in_file_manager_label() -> &'static str {
    if cfg!(target_os = "macos") {
        "Show in Finder"
    } else if cfg!(target_os = "windows") {
        "Show in Explorer"
    } else {
        "Show in File Manager"
    }
}

impl BuildsModal {
    /// Context menu entries of a saved build or folder row.
    #[must_use]
    pub fn row_menu(&self, row: SelectedRow, cx: &Context<Self>) -> Vec<MenuItem> {
        match row.kind {
            SavedKind::Build => self.build_row_menu(row, cx),
            SavedKind::Folder => self.folder_row_menu(row, cx),
        }
    }

    fn build_row_menu(&self, row: SelectedRow, cx: &Context<Self>) -> Vec<MenuItem> {
        let modal = cx.entity().downgrade();
        let busy = self.busy;
        let open = open_entry(&modal, row.clone(), busy);
        let rename = rename_entry(&modal, row.clone(), busy);
        let dup_row = row.clone();
        let duplicate = duplicate_entry(&modal, move |this, window, cx| {
            this.start_row_action(dup_row.clone(), "copy", window, cx);
        })
        .disabled(busy);
        let copy_row = row.clone();
        let copy = copy_entry(&modal, move |this, _, cx| {
            this.set_clipboard(false, copy_row.clone(), cx);
        })
        .disabled(busy);
        let cut_row = row.clone();
        let cut = view_entry("Cut", IconName::Scissors, &modal, move |this, _, cx| {
            this.set_clipboard(true, cut_row.clone(), cx);
        })
        .shortcut(mod_key("X"))
        .disabled(busy);
        let reveal = reveal_entry(&modal, row.clone());
        let delete = delete_entry(&modal, row, busy);

        join_groups([
            vec![open],
            vec![rename, duplicate],
            vec![copy, cut],
            vec![reveal],
            vec![delete],
        ])
    }

    fn folder_row_menu(&self, row: SelectedRow, cx: &Context<Self>) -> Vec<MenuItem> {
        let modal = cx.entity().downgrade();
        let busy = self.busy;
        let open = open_entry(&modal, row.clone(), busy);
        let new_build = view_entry("New build here", IconName::FilePlus, &modal, |_, _, cx| {
            cx.emit(BuildsModalEvent::NewBuild);
        })
        .disabled(!self.options.allow_new_build);
        let folder_row = row.clone();
        let new_folder = view_entry(
            "New folder",
            IconName::FolderPlus,
            &modal,
            move |this, window, cx| {
                this.open_new_folder_in(folder_row.clone(), window, cx);
            },
        )
        .disabled(busy);
        let rename = rename_entry(&modal, row.clone(), busy);
        let reveal = reveal_entry(&modal, row.clone());
        let delete = delete_entry(&modal, row, busy);

        join_groups([
            vec![open],
            vec![new_build, new_folder],
            vec![rename],
            vec![reveal],
            vec![delete],
        ])
    }

    /// Context menu entries of empty space in the build list.
    #[must_use]
    pub fn empty_menu(&self, cx: &Context<Self>) -> Vec<MenuItem> {
        let modal = cx.entity().downgrade();
        let busy = self.busy;
        let new_build = view_entry("New build", IconName::FilePlus, &modal, |_, _, cx| {
            cx.emit(BuildsModalEvent::NewBuild);
        })
        .shortcut(mod_key("N"))
        .disabled(!self.options.allow_new_build);
        let new_folder = view_entry(
            "New folder",
            IconName::FolderPlus,
            &modal,
            |this, window, cx| {
                this.open_new_folder(window, cx);
            },
        )
        .disabled(busy);
        let paste = view_entry(
            "Paste",
            IconName::ClipboardPaste,
            &modal,
            |this, window, cx| {
                this.paste_clipboard(window, cx);
            },
        )
        .shortcut(mod_key("V"))
        .disabled(busy || self.clipboard.is_none());

        join_groups([vec![new_build, new_folder], vec![paste]])
    }

    /// Opens `row` (a folder) and starts the inline `New Folder` form inside it.
    fn open_new_folder_in(
        &mut self,
        row: SelectedRow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy {
            return;
        }
        self.open_row(row, cx);
        self.open_new_folder(window, cx);
    }

    /// Resolves the on-disk file or directory of `row`.
    ///
    /// # Errors
    ///
    /// Returns an error if the path is invalid or does not exist on disk.
    pub fn entry_disk_path(&self, row: &SelectedRow, cx: &App) -> Result<PathBuf, String> {
        self.session
            .read(cx)
            .build_session()
            .library()
            .saved_entry_path(row.kind, &row.path)
            .map_err(|err| err.to_string())
    }

    /// Reveals the file or directory of `row` in the system file manager.
    fn reveal_row(&mut self, row: &SelectedRow, cx: &mut Context<Self>) {
        match self.entry_disk_path(row, cx) {
            Ok(path) => cx.reveal_path(&path),
            Err(message) => {
                self.banner = Some(DialogBanner {
                    is_error: true,
                    message,
                });
                cx.notify();
            }
        }
    }
}

fn open_entry(modal: &WeakEntity<BuildsModal>, row: SelectedRow, busy: bool) -> MenuItem {
    view_entry("Open", IconName::FolderOpen, modal, move |this, _, cx| {
        this.open_row(row.clone(), cx);
    })
    .shortcut("Enter")
    .disabled(busy)
}

fn rename_entry(modal: &WeakEntity<BuildsModal>, row: SelectedRow, busy: bool) -> MenuItem {
    view_entry(
        "Rename",
        IconName::Pencil,
        modal,
        move |this, window, cx| {
            this.start_row_action(row.clone(), "rename", window, cx);
        },
    )
    .shortcut("F2")
    .disabled(busy)
}

fn reveal_entry(modal: &WeakEntity<BuildsModal>, row: SelectedRow) -> MenuItem {
    view_entry(
        reveal_in_file_manager_label(),
        IconName::FolderSearch,
        modal,
        move |this, _, cx| {
            this.reveal_row(&row, cx);
        },
    )
}

fn delete_entry(modal: &WeakEntity<BuildsModal>, row: SelectedRow, busy: bool) -> MenuItem {
    danger_entry("Delete", modal, move |this, window, cx| {
        this.start_row_action(row.clone(), "delete", window, cx);
    })
    .shortcut(delete_key())
    .disabled(busy)
}
