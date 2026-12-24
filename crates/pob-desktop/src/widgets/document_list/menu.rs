//! Context menus of saved documents: documents, folders, and empty space.

use gpui::{Context, WeakEntity, Window};
use rubigo::{IconName, MenuItem};

use super::{DocumentListLabels, EntryId, EntryKind};
use crate::widgets::context_menu::{
    copy_entry, danger_entry, delete_key, duplicate_entry, join_groups, mod_key, view_entry,
};

/// Callbacks wired into the standard document, folder, and empty-space context menus.
pub(crate) struct DocumentMenuActions<V> {
    pub(crate) open: fn(&mut V, EntryId, &mut Context<V>),
    pub(crate) rename: fn(&mut V, EntryId, &mut Window, &mut Context<V>),
    pub(crate) duplicate: fn(&mut V, EntryId, &mut Window, &mut Context<V>),
    pub(crate) copy_clip: fn(&mut V, EntryId, &mut Context<V>),
    pub(crate) cut_clip: fn(&mut V, EntryId, &mut Context<V>),
    pub(crate) reveal: fn(&mut V, &EntryId, &mut Context<V>),
    pub(crate) delete: fn(&mut V, EntryId, &mut Window, &mut Context<V>),
    pub(crate) new_document: fn(&mut V, &mut Context<V>),
    pub(crate) new_folder: fn(&mut V, &mut Window, &mut Context<V>),
    pub(crate) new_folder_in: fn(&mut V, EntryId, &mut Window, &mut Context<V>),
    pub(crate) paste: fn(&mut V, &mut Window, &mut Context<V>),
}

impl<V> Clone for DocumentMenuActions<V> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<V> Copy for DocumentMenuActions<V> {}

/// Label of the menu entry that reveals a saved document or folder in the system file manager.
#[must_use]
pub const fn reveal_in_file_manager_label() -> &'static str {
    if cfg!(target_os = "macos") {
        "Show in Finder"
    } else {
        "Show in Explorer"
    }
}

/// Builds the context menu entries of a document or folder row.
#[must_use]
pub(crate) fn row_menu_items<V: 'static>(
    entry: EntryId,
    labels: DocumentListLabels,
    busy: bool,
    view: &WeakEntity<V>,
    actions: DocumentMenuActions<V>,
) -> Vec<MenuItem> {
    match entry.kind {
        EntryKind::Document => document_row_menu(entry, busy, view, actions),
        EntryKind::Folder => folder_row_menu(entry, labels, busy, view, actions),
    }
}

/// Builds the context menu entries of empty space in a document list.
#[must_use]
pub(crate) fn empty_menu_items<V: 'static>(
    labels: DocumentListLabels,
    busy: bool,
    has_clipboard: bool,
    view: &WeakEntity<V>,
    actions: DocumentMenuActions<V>,
) -> Vec<MenuItem> {
    let new_label = format!("New {}", labels.noun_singular);
    let new_doc = view_entry(new_label, IconName::FilePlus, view, move |this, _, cx| {
        (actions.new_document)(this, cx);
    })
    .shortcut(mod_key("N"));
    let new_folder = view_entry(
        "New folder",
        IconName::FolderPlus,
        view,
        move |this, window, cx| {
            (actions.new_folder)(this, window, cx);
        },
    )
    .disabled(busy);
    let paste = view_entry(
        "Paste",
        IconName::ClipboardPaste,
        view,
        move |this, window, cx| {
            (actions.paste)(this, window, cx);
        },
    )
    .shortcut(mod_key("V"))
    .disabled(busy || !has_clipboard);

    join_groups([vec![new_doc, new_folder], vec![paste]])
}

fn document_row_menu<V: 'static>(
    entry: EntryId,
    busy: bool,
    view: &WeakEntity<V>,
    actions: DocumentMenuActions<V>,
) -> Vec<MenuItem> {
    let open = open_entry(view, entry.clone(), busy, actions.open);
    let rename = rename_entry(view, entry.clone(), busy, actions.rename);
    let dup_entry = entry.clone();
    let duplicate = duplicate_entry(view, move |this, window, cx| {
        (actions.duplicate)(this, dup_entry.clone(), window, cx);
    })
    .disabled(busy);
    let copy_target = entry.clone();
    let copy = copy_entry(view, move |this, _, cx| {
        (actions.copy_clip)(this, copy_target.clone(), cx);
    })
    .disabled(busy);
    let cut_target = entry.clone();
    let cut = view_entry("Cut", IconName::Scissors, view, move |this, _, cx| {
        (actions.cut_clip)(this, cut_target.clone(), cx);
    })
    .shortcut(mod_key("X"))
    .disabled(busy);
    let reveal = reveal_entry(view, entry.clone(), actions.reveal);
    let delete = delete_entry(view, entry, busy, actions.delete);

    join_groups([
        vec![open],
        vec![rename, duplicate],
        vec![copy, cut],
        vec![reveal],
        vec![delete],
    ])
}

fn folder_row_menu<V: 'static>(
    entry: EntryId,
    labels: DocumentListLabels,
    busy: bool,
    view: &WeakEntity<V>,
    actions: DocumentMenuActions<V>,
) -> Vec<MenuItem> {
    let open = open_entry(view, entry.clone(), busy, actions.open);
    let new_here = format!("New {} here", labels.noun_singular);
    let new_doc = view_entry(new_here, IconName::FilePlus, view, move |this, _, cx| {
        (actions.new_document)(this, cx);
    });
    let folder_entry = entry.clone();
    let new_folder = view_entry(
        "New folder",
        IconName::FolderPlus,
        view,
        move |this, window, cx| {
            (actions.new_folder_in)(this, folder_entry.clone(), window, cx);
        },
    )
    .disabled(busy);
    let rename = rename_entry(view, entry.clone(), busy, actions.rename);
    let reveal = reveal_entry(view, entry.clone(), actions.reveal);
    let delete = delete_entry(view, entry, busy, actions.delete);

    join_groups([
        vec![open],
        vec![new_doc, new_folder],
        vec![rename],
        vec![reveal],
        vec![delete],
    ])
}

fn open_entry<V: 'static>(
    view: &WeakEntity<V>,
    entry: EntryId,
    busy: bool,
    run: fn(&mut V, EntryId, &mut Context<V>),
) -> MenuItem {
    view_entry("Open", IconName::FolderOpen, view, move |this, _, cx| {
        run(this, entry.clone(), cx);
    })
    .shortcut("Enter")
    .disabled(busy)
}

fn rename_entry<V: 'static>(
    view: &WeakEntity<V>,
    entry: EntryId,
    busy: bool,
    run: fn(&mut V, EntryId, &mut Window, &mut Context<V>),
) -> MenuItem {
    view_entry("Rename", IconName::Pencil, view, move |this, window, cx| {
        run(this, entry.clone(), window, cx);
    })
    .shortcut("F2")
    .disabled(busy)
}

fn reveal_entry<V: 'static>(
    view: &WeakEntity<V>,
    entry: EntryId,
    run: fn(&mut V, &EntryId, &mut Context<V>),
) -> MenuItem {
    view_entry(
        reveal_in_file_manager_label(),
        IconName::FolderSearch,
        view,
        move |this, _, cx| {
            run(this, &entry, cx);
        },
    )
}

fn delete_entry<V: 'static>(
    view: &WeakEntity<V>,
    entry: EntryId,
    busy: bool,
    run: fn(&mut V, EntryId, &mut Window, &mut Context<V>),
) -> MenuItem {
    danger_entry("Delete", view, move |this, window, cx| {
        run(this, entry.clone(), window, cx);
    })
    .shortcut(delete_key())
    .disabled(busy)
}
