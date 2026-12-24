//! List changes, inline form submission, drag-and-drop moves, clipboard paste, and context menus
//! of a [`DocumentHome`].

use gpui::{Context, KeyDownEvent, Window};
use rubigo::MenuItem;

use super::{DocumentHome, ListChange, ListDone};
use crate::dialogs::form_helpers::InputCallbacks;
use crate::widgets::document_list::forms::{EntryMode, PendingAction};
use crate::widgets::document_list::menu::{DocumentMenuActions, empty_menu_items, row_menu_items};
use crate::widgets::document_list::rules::{
    can_move_to, destination_path, folder_of, has_separator, is_empty_folder, join_path,
};
use crate::widgets::document_list::{ClipboardMode, EntryId, EntryKind, ListClipboard};

pub(super) fn open_row<H: DocumentHome>(home: &mut H, row: EntryId, cx: &mut Context<H>) {
    let state = home.list_state_mut();
    if state.busy {
        return;
    }
    state.pending = None;
    match row.kind {
        EntryKind::Folder => home.show_folder(row.path, cx),
        EntryKind::Document => home.open_document(row.path, cx),
    }
}

pub(super) fn open_new_folder<H: DocumentHome>(
    home: &mut H,
    window: &mut Window,
    cx: &mut Context<H>,
) {
    if home.list_state().busy {
        return;
    }
    let pending = PendingAction::new_folder(
        InputCallbacks::new(H::submit_pending, H::cancel_pending),
        window,
        cx,
    );
    home.list_state_mut().pending = Some(pending);
    cx.notify();
}

pub(super) fn start_row_action<H: DocumentHome>(
    home: &mut H,
    row: EntryId,
    action: &'static str,
    window: &mut Window,
    cx: &mut Context<H>,
) {
    if home.list_state().busy {
        return;
    }
    if row.kind == EntryKind::Document {
        home.list_state_mut().selected = Some(row.path.clone());
    }
    match action {
        "rename" | "copy" => {
            let mode = if action == "copy" {
                EntryMode::Copy
            } else {
                EntryMode::Rename
            };
            let folders: Vec<String> = home.folder_paths().into_iter().map(str::to_owned).collect();
            let pending = PendingAction::entry(
                mode,
                row,
                folders.iter().map(String::as_str),
                H::LABELS,
                |this: &mut H| this.list_state_mut().pending.as_mut(),
                InputCallbacks::new(H::submit_pending, H::cancel_pending),
                window,
                cx,
            );
            home.list_state_mut().pending = Some(pending);
            cx.notify();
        }
        "delete" => {
            let empty = row.kind == EntryKind::Folder
                && is_empty_folder(home.document_paths(), home.folder_paths(), &row.path);
            if empty {
                run_delete(home, row, window, cx);
            } else {
                let non_empty_folder = row.kind == EntryKind::Folder;
                let pending = PendingAction::delete(row, non_empty_folder, window, cx);
                home.list_state_mut().pending = Some(pending);
                cx.notify();
            }
        }
        _ => {}
    }
}

pub(super) fn submit_pending<H: DocumentHome>(
    home: &mut H,
    window: &mut Window,
    cx: &mut Context<H>,
) {
    let state = home.list_state();
    if state.busy {
        return;
    }
    let Some(pending) = &state.pending else {
        return;
    };
    match pending {
        PendingAction::NewFolder { input, .. } => {
            let name = input.read(cx).text().trim().to_owned();
            if name.is_empty() || has_separator(&name) {
                return;
            }
            let path = join_path(&state.folder, &name);
            run_change(home, ListChange::CreateFolder(path), window, cx);
        }
        PendingAction::Entry {
            mode,
            entry,
            input,
            target_folder,
            ..
        } => {
            let name = input.read(cx).text().trim().to_owned();
            if name.is_empty() || has_separator(&name) {
                return;
            }
            let to = join_path(target_folder, &name);
            if to == entry.path {
                return;
            }
            let change = ListChange::Transfer {
                copy: *mode == EntryMode::Copy,
                kind: entry.kind,
                from: entry.path.clone(),
                to,
            };
            run_change(home, change, window, cx);
        }
        PendingAction::Delete { entry, .. } => {
            let entry = entry.clone();
            run_delete(home, entry, window, cx);
        }
    }
}

pub(super) fn move_row_to_folder<H: DocumentHome>(
    home: &mut H,
    row: EntryId,
    target_folder: &str,
    window: &mut Window,
    cx: &mut Context<H>,
) {
    if home.list_state().busy || !can_move_to(&row, target_folder) {
        return;
    }
    transfer_into(home, false, row, target_folder, window, cx);
}

pub(super) fn set_clipboard<H: DocumentHome>(
    home: &mut H,
    is_cut: bool,
    row: EntryId,
    cx: &mut Context<H>,
) {
    home.list_state_mut().clipboard = Some(ListClipboard {
        mode: if is_cut {
            ClipboardMode::Cut
        } else {
            ClipboardMode::Copy
        },
        entry: row,
    });
    cx.notify();
}

pub(super) fn paste_clipboard<H: DocumentHome>(
    home: &mut H,
    window: &mut Window,
    cx: &mut Context<H>,
) {
    let state = home.list_state_mut();
    if state.busy {
        return;
    }
    let Some(clip) = state.clipboard.take() else {
        return;
    };
    let folder = state.folder.clone();
    if folder_of(&clip.entry.path) == folder {
        if clip.mode == ClipboardMode::Copy {
            home.start_row_action(clip.entry, "copy", window, cx);
        } else {
            cx.notify();
        }
        return;
    }
    if !can_move_to(&clip.entry, &folder) {
        let message = match clip.mode {
            ClipboardMode::Copy => "A folder cannot be copied into itself.",
            ClipboardMode::Cut => "A folder cannot be moved into itself.",
        };
        state.show_error(message.to_owned());
        cx.notify();
        return;
    }
    let copy = clip.mode == ClipboardMode::Copy;
    transfer_into(home, copy, clip.entry, &folder, window, cx);
}

/// Copies or moves `row` into `folder` under a free name.
fn transfer_into<H: DocumentHome>(
    home: &mut H,
    copy: bool,
    row: EntryId,
    folder: &str,
    window: &mut Window,
    cx: &mut Context<H>,
) {
    let to = destination_path(home.document_paths(), &row, folder);
    let change = ListChange::Transfer {
        copy,
        kind: row.kind,
        from: row.path,
        to,
    };
    run_change(home, change, window, cx);
}

pub(super) fn row_menu<H: DocumentHome>(home: &H, row: EntryId, cx: &Context<H>) -> Vec<MenuItem> {
    row_menu_items(
        row,
        H::LABELS,
        home.list_state().busy,
        &cx.entity().downgrade(),
        menu_actions::<H>(),
    )
}

pub(super) fn empty_menu<H: DocumentHome>(home: &H, cx: &Context<H>) -> Vec<MenuItem> {
    space_menu(home, menu_actions(), cx)
}

pub(super) fn top_folder_menu<H: DocumentHome>(home: &H, cx: &Context<H>) -> Vec<MenuItem> {
    let actions = DocumentMenuActions {
        new_folder: |this: &mut H, window, cx| {
            this.show_folder(String::new(), cx);
            this.open_new_folder(window, cx);
        },
        paste: |this, window, cx| {
            this.show_folder(String::new(), cx);
            this.paste_clipboard(window, cx);
        },
        ..menu_actions()
    };
    space_menu(home, actions, cx)
}

fn space_menu<H: DocumentHome>(
    home: &H,
    actions: DocumentMenuActions<H>,
    cx: &Context<H>,
) -> Vec<MenuItem> {
    let state = home.list_state();
    empty_menu_items(
        H::LABELS,
        state.busy,
        state.clipboard.is_some(),
        &cx.entity().downgrade(),
        actions,
    )
}

fn menu_actions<H: DocumentHome>() -> DocumentMenuActions<H> {
    DocumentMenuActions {
        open: H::open_row,
        rename: |this, row, window, cx| this.start_row_action(row, "rename", window, cx),
        duplicate: |this, row, window, cx| this.start_row_action(row, "copy", window, cx),
        copy_clip: |this, row, cx| this.set_clipboard(false, row, cx),
        cut_clip: |this, row, cx| this.set_clipboard(true, row, cx),
        reveal: reveal_row,
        delete: |this, row, window, cx| this.start_row_action(row, "delete", window, cx),
        new_document: H::new_document,
        new_folder: H::open_new_folder,
        new_folder_in: open_new_folder_in,
        paste: H::paste_clipboard,
    }
}

/// Opens the folder `row` and starts the inline `New Folder` form in it.
fn open_new_folder_in<H: DocumentHome>(
    home: &mut H,
    row: EntryId,
    window: &mut Window,
    cx: &mut Context<H>,
) {
    if home.list_state().busy {
        return;
    }
    home.open_row(row, cx);
    home.open_new_folder(window, cx);
}

/// Reveals the file or directory of `row` in the file manager of the system.
fn reveal_row<H: DocumentHome>(home: &mut H, row: &EntryId, cx: &mut Context<H>) {
    match home.entry_disk_path(row, cx) {
        Ok(path) => cx.reveal_path(&path),
        Err(message) => {
            home.list_state_mut().show_error(message);
            cx.notify();
        }
    }
}

fn run_delete<H: DocumentHome>(
    home: &mut H,
    row: EntryId,
    window: &mut Window,
    cx: &mut Context<H>,
) {
    let change = ListChange::Delete {
        kind: row.kind,
        path: row.path,
    };
    run_change(home, change, window, cx);
}

/// The path of a document or folder at `path` after the move of the folder `from` to `to`.
fn moved_path(path: &str, from: &str, to: &str) -> Option<String> {
    let rest = path.strip_prefix(from)?;
    (rest.is_empty() || rest.starts_with('/')).then(|| format!("{to}{rest}"))
}

/// Follows a finished `change`: a copied or moved document becomes the selected one, and the open
/// folder and the selected document stay the same in a moved folder.
fn follow_change<H: DocumentHome>(home: &mut H, change: &ListChange) {
    let state = home.list_state_mut();
    let ListChange::Transfer {
        copy,
        kind,
        from,
        to,
    } = change
    else {
        return;
    };
    match kind {
        EntryKind::Document => {
            state.selected = Some(to.clone());
            state.reveal.set(true);
        }
        EntryKind::Folder if !copy => {
            if let Some(folder) = moved_path(&state.folder, from, to) {
                state.folder = folder;
            }
            if let Some(path) = &state.selected
                && let Some(path) = moved_path(path, from, to)
            {
                state.selected = Some(path);
            }
        }
        EntryKind::Folder => {}
    }
}

/// Opens the nearest folder that still exists, and drops a selected document that is gone.
pub(super) fn keep_place<H: DocumentHome>(home: &mut H) {
    let state = home.list_state();
    let mut folder = state.folder.as_str();
    let folders = home.folder_paths();
    while !folder.is_empty() && !folders.contains(&folder) {
        folder = folder_of(folder);
    }
    let folder = folder.to_owned();
    let paths = home.document_paths();
    let selected = state
        .selected
        .clone()
        .filter(|selected| paths.contains(&selected.as_str()));
    let state = home.list_state_mut();
    state.folder = folder;
    state.selected = selected;
    state.loaded = true;
}

pub(super) fn is_cut<H: DocumentHome>(home: &H, entry: &EntryId) -> bool {
    home.list_state()
        .clipboard
        .as_ref()
        .is_some_and(|clip| clip.mode == ClipboardMode::Cut && clip.entry == *entry)
}

pub(super) fn edit_with_key<H: DocumentHome>(
    home: &mut H,
    entry: &EntryId,
    event: &KeyDownEvent,
    window: &mut Window,
    cx: &mut Context<H>,
) -> bool {
    let mods = event.keystroke.modifiers;
    let is_cmd = mods.secondary(cx) && !mods.alt && !mods.shift;
    match event.keystroke.key.as_str() {
        "x" if is_cmd => home.set_clipboard(true, entry.clone(), cx),
        "f2" if !mods.modified() => {
            home.start_row_action(entry.clone(), "rename", window, cx);
        }
        "delete" | "backspace" if !mods.modified() => {
            home.start_row_action(entry.clone(), "delete", window, cx);
        }
        _ => return false,
    }
    true
}

/// Runs `change`, then shows the new list.
fn run_change<H: DocumentHome>(
    home: &mut H,
    change: ListChange,
    window: &mut Window,
    cx: &mut Context<H>,
) {
    let state = home.list_state_mut();
    state.busy = true;
    state.banner = None;
    let weak = cx.entity().downgrade();
    let window_handle = window.window_handle();
    let finished = change.clone();
    let done: ListDone<H::List> = Box::new(move |result, cx| {
        let _ = window_handle.update(cx, |_, window, cx| {
            let _ = weak.update(cx, |this, cx| {
                match result {
                    Ok(list) => {
                        follow_change(this, &finished);
                        this.show_list(list, cx);
                        let state = this.list_state_mut();
                        state.list_from_change = true;
                        let form_closed = state.pending.take().is_some();
                        // The focus was in a closed form; keep the focus in the home page.
                        if form_closed || state.selected.is_some() {
                            window.focus(&state.focus, cx);
                        }
                    }
                    Err(message) => this.list_state_mut().show_error(message),
                }
                this.list_state_mut().busy = false;
                cx.notify();
            });
        });
    });
    home.change_list(change, done, cx);
    cx.notify();
}
