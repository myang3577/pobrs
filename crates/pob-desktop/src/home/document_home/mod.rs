//! What every tool home page shares: the open folder, the selection, the inline forms, the list
//! clipboard, the banner, the list changes that the library of the tool runs, and the list
//! column. A home page keeps its own document list and implements [`DocumentHome`].

mod actions;
mod render;

use std::path::PathBuf;

use gpui::{App, Context, Entity, FocusHandle, Focusable, SharedString, Task, Window};
use rubigo::TextInput;

use crate::dialogs::form_helpers::ListHandles;
use crate::widgets::document_list::forms::PendingAction;
use crate::widgets::document_list::{
    DocumentListLabels, EntryId, EntryKind, ListBanner, ListClipboard,
};

pub(crate) use render::{
    back_button, home_column, home_root, render_list_column, render_toolbar, subscribe_search,
};

/// A change of the saved documents and folders that the library of a tool runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListChange {
    /// Creates the folder at this path.
    CreateFolder(String),
    /// Copies or moves (renames) a document or folder.
    Transfer {
        /// `true` copies, `false` moves.
        copy: bool,
        /// Document or folder.
        kind: EntryKind,
        /// The path of the entry.
        from: String,
        /// The new path.
        to: String,
    },
    /// Deletes a document or folder.
    Delete {
        /// Document or folder.
        kind: EntryKind,
        /// The path of the entry.
        path: String,
    },
}

/// Receives the list after a [`ListChange`], or the error message.
pub type ListDone<L> = Box<dyn FnOnce(Result<L, String>, &mut App)>;

/// The list state of a home page.
pub struct ListState {
    /// Open folder path (`""` at the root).
    pub(crate) folder: String,
    /// Raw search text.
    pub(crate) search: String,
    pub(crate) selected: Option<EntryId>,
    pub(crate) pending: Option<PendingAction>,
    pub(crate) clipboard: Option<ListClipboard>,
    pub(crate) banner: Option<ListBanner>,
    /// A list change or an open runs.
    pub(crate) busy: bool,
    /// The list came from a change, so the first list query does not replace it.
    pub(crate) list_from_change: bool,
    pub(crate) handles: ListHandles,
    pub(crate) search_input: Entity<TextInput>,
    load_task: Option<Task<()>>,
}

impl ListState {
    /// A state that opens `folder` and selects `selected`, with `search_input` as the search.
    pub(crate) fn new<V: 'static>(
        folder: String,
        selected: Option<EntryId>,
        banner: Option<ListBanner>,
        search_input: Entity<TextInput>,
        cx: &mut Context<V>,
    ) -> Self {
        Self {
            folder,
            search: String::new(),
            selected,
            pending: None,
            clipboard: None,
            banner,
            busy: false,
            list_from_change: false,
            handles: ListHandles::new(cx),
            search_input,
            load_task: None,
        }
    }

    /// Shows the error `message` in the banner.
    pub(crate) fn show_error(&mut self, message: String) {
        self.banner = Some(ListBanner {
            is_error: true,
            message,
        });
    }
}

/// A tool home page with a document list: Builds or Atlas trees.
pub trait DocumentHome: Focusable + Sized + 'static {
    /// The saved documents and folders that the library lists.
    type List: 'static;

    /// The wording and element IDs of the list.
    const LABELS: DocumentListLabels;

    /// The list state.
    fn list_state(&self) -> &ListState;

    /// The list state to change.
    fn list_state_mut(&mut self) -> &mut ListState;

    /// Shows `list`.
    fn set_list(&mut self, list: Self::List);

    /// The paths of the saved documents.
    fn document_paths(&self) -> Vec<&str>;

    /// The paths of the folders.
    fn folder_paths(&self) -> Vec<&str>;

    /// Lists the saved documents and folders in the background.
    fn query_list(&self, cx: &App) -> Task<Result<Self::List, String>>;

    /// Runs `change` in the background and calls `done` with the new list.
    fn change_list(
        &mut self,
        change: ListChange,
        done: ListDone<Self::List>,
        cx: &mut Context<Self>,
    );

    /// Opens the saved document at `path`.
    fn open_document(&mut self, path: String, cx: &mut Context<Self>);

    /// Starts a new document (`New <document>` and `Ctrl/Cmd+N`).
    fn new_document(&mut self, cx: &mut Context<Self>);

    /// Returns to the open document (Back and Escape).
    fn go_back(&mut self, cx: &mut Context<Self>);

    /// The file or directory on disk of `row`.
    ///
    /// # Errors
    ///
    /// Returns an error if the path is invalid or does not exist on disk.
    fn entry_disk_path(&self, row: &EntryId, cx: &App) -> Result<PathBuf, String>;

    /// Lists the saved documents again, for example after a save or another user folder.
    fn reload_list(&mut self, cx: &mut Context<Self>) {
        self.list_state_mut().list_from_change = false;
        let query = self.query_list(cx);
        let task = cx.spawn(async move |this, cx| {
            let result = query.await;
            let _ = this.update(cx, |home, cx| {
                match result {
                    Ok(list) if !home.list_state().list_from_change => home.set_list(list),
                    Ok(_) => {}
                    Err(message) => home.list_state_mut().show_error(message),
                }
                cx.notify();
            });
        });
        self.list_state_mut().load_task = Some(task);
    }

    /// Shows `banner` above the list, or clears it.
    fn set_banner(&mut self, banner: Option<ListBanner>, cx: &mut Context<Self>) {
        self.list_state_mut().banner = banner;
        cx.notify();
    }

    /// Current status or error banner, if any.
    fn banner(&self) -> Option<&ListBanner> {
        self.list_state().banner.as_ref()
    }

    /// Currently open folder path (`""` at the root).
    fn open_folder(&self) -> &str {
        &self.list_state().folder
    }

    /// Currently selected row, if any.
    fn selected(&self) -> Option<&EntryId> {
        self.list_state().selected.as_ref()
    }

    /// Active inline form label (`"New Folder"`, `"Rename Build"`, `"Confirm Delete"`, etc.).
    fn pending_label(&self) -> Option<String> {
        self.list_state()
            .pending
            .as_ref()
            .map(|pending| pending.aria_label(Self::LABELS))
    }

    /// Whether the list clipboard holds a copied or cut entry.
    fn has_clipboard(&self) -> bool {
        self.list_state().clipboard.is_some()
    }

    /// Focus handle of the search input.
    fn search_focus_handle(&self, cx: &App) -> FocusHandle {
        self.list_state().search_input.focus_handle(cx)
    }

    /// Sets the search filter text.
    fn set_search(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        let text = text.into();
        self.list_state_mut().search = text.to_string();
        self.list_state()
            .search_input
            .clone()
            .update(cx, |field, cx| field.set_text(text, cx));
        cx.notify();
    }

    /// Selects a row and clears any inline form when the selection changes.
    fn select_row(&mut self, row: EntryId, cx: &mut Context<Self>) {
        let state = self.list_state_mut();
        if state.selected.as_ref() != Some(&row) {
            state.selected = Some(row);
            state.pending = None;
            cx.notify();
        }
    }

    /// Opens `folder` from the breadcrumb bar (clears the selection, keeps the search).
    fn navigate_breadcrumb(&mut self, folder: String, cx: &mut Context<Self>) {
        let state = self.list_state_mut();
        state.selected = None;
        state.pending = None;
        state.folder = folder;
        cx.notify();
    }

    /// Opens a folder or a saved document.
    fn open_row(&mut self, row: EntryId, cx: &mut Context<Self>) {
        actions::open_row(self, row, cx);
    }

    /// Opens the inline `New Folder` form.
    fn open_new_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        actions::open_new_folder(self, window, cx);
    }

    /// Opens inline Rename (`"rename"`), Copy (`"copy"`), or Delete (`"delete"`) for `row`. An
    /// empty folder is deleted at once.
    fn start_row_action(
        &mut self,
        row: EntryId,
        action: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        actions::start_row_action(self, row, action, window, cx);
    }

    /// Sets the name input text of the inline form.
    fn set_pending_name(&mut self, text: &str, cx: &mut Context<Self>) {
        if let Some(pending) = &self.list_state().pending {
            pending.set_input_text(text, cx);
            cx.notify();
        }
    }

    /// Sets the target folder of the inline Rename or Copy form.
    fn set_pending_folder(&mut self, folder: &str, cx: &mut Context<Self>) {
        if let Some(pending) = &mut self.list_state_mut().pending {
            pending.set_target_folder(folder, cx);
            cx.notify();
        }
    }

    /// Submits the inline form.
    fn submit_pending(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        actions::submit_pending(self, window, cx);
    }

    /// Cancels the inline form and returns the focus to the list.
    fn cancel_pending(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.list_state_mut();
        // The focus was in the form, which goes away; keep the focus in the list.
        if state.pending.take().is_some() || state.selected.is_some() {
            window.focus(&state.handles.focus, cx);
        }
        cx.notify();
    }

    /// Moves `row` into `target_folder` (drag-and-drop and cut-paste).
    fn move_row_to_folder(
        &mut self,
        row: EntryId,
        target_folder: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        actions::move_row_to_folder(self, row, target_folder, window, cx);
    }

    /// Copies or cuts `row` into the list clipboard.
    fn set_clipboard(&mut self, is_cut: bool, row: EntryId, cx: &mut Context<Self>) {
        actions::set_clipboard(self, is_cut, row, cx);
    }

    /// Copies the selected row into the list clipboard, if any.
    fn copy_selected(&mut self, cx: &mut Context<Self>) {
        if let Some(row) = self.list_state().selected.clone() {
            self.set_clipboard(false, row, cx);
        }
    }

    /// Pastes the list clipboard entry into the open folder.
    fn paste_clipboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        actions::paste_clipboard(self, window, cx);
    }

    /// Context menu entries of a document or folder row.
    fn row_menu(&self, row: EntryId, cx: &Context<Self>) -> Vec<rubigo::MenuItem> {
        actions::row_menu(self, row, cx)
    }

    /// Context menu entries of empty space in the list.
    fn empty_menu(&self, cx: &Context<Self>) -> Vec<rubigo::MenuItem> {
        actions::empty_menu(self, cx)
    }
}
