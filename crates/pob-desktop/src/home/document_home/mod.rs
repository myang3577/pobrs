//! What every tool home page shares: the open folder, the selection, the inline forms, the list
//! clipboard, the banner, the list changes that the library of the tool runs, the folder chips,
//! and the cards. A home page keeps its own document list and implements [`DocumentHome`].

mod actions;
mod age;
mod cards;
mod folders;
mod render;

use std::cell::Cell;
use std::path::PathBuf;

use gpui::{
    App, Context, Entity, FocusHandle, Focusable, KeyDownEvent, Render, SharedString, Task,
    UniformListScrollHandle, Window,
};
use rubigo::TextInput;

use crate::widgets::document_list::forms::PendingAction;
use crate::widgets::document_list::{
    DocumentListLabels, EntryId, EntryKind, ListBanner, ListClipboard,
};

pub use cards::{CardArt, DocumentCard};
pub(crate) use render::{
    home_column, home_root, render_list_column, render_toolbar, subscribe_search,
};

/// The drag of a card or a folder chip onto a folder chip.
#[derive(Debug, Clone)]
struct DocumentDrag(EntryId);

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
    /// The path of the selected document.
    pub(crate) selected: Option<String>,
    pub(crate) pending: Option<PendingAction>,
    pub(crate) clipboard: Option<ListClipboard>,
    pub(crate) banner: Option<ListBanner>,
    /// A list change or an open runs.
    pub(crate) busy: bool,
    /// The list came from a change, so the first list query does not replace it.
    pub(crate) list_from_change: bool,
    /// The first list arrived.
    loaded: bool,
    /// The focus of the cards.
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
    /// The number of columns of cards.
    columns: usize,
    /// The next render scrolls the selected card into view.
    reveal: Cell<bool>,
    pub(crate) search_input: Entity<TextInput>,
    load_task: Option<Task<()>>,
}

impl ListState {
    /// A state that opens `folder` and selects `selected`, with `search_input` as the search.
    pub(crate) fn new<V: 'static>(
        folder: String,
        selected: Option<String>,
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
            loaded: false,
            focus: cx.focus_handle().tab_stop(true),
            scroll: UniformListScrollHandle::new(),
            columns: 2,
            reveal: Cell::new(true),
            search_input,
            load_task: None,
        }
    }

    /// Opens the top folder and drops the selection, the inline form, and the clipboard, for
    /// another library.
    pub(crate) fn reset(&mut self) {
        self.folder.clear();
        self.selected = None;
        self.pending = None;
        self.clipboard = None;
    }

    /// Shows the error `message` in the banner.
    pub(crate) fn show_error(&mut self, message: String) {
        self.banner = Some(ListBanner {
            is_error: true,
            message,
        });
    }
}

/// A tool home page with saved documents: Builds or Atlas trees.
pub trait DocumentHome: Focusable + Render + Sized + 'static {
    /// The saved documents and folders that the library lists.
    type List: 'static;

    /// The wording and element IDs of the list.
    const LABELS: DocumentListLabels;

    /// The list state.
    fn list_state(&self) -> &ListState;

    /// The list state to change.
    fn list_state_mut(&mut self) -> &mut ListState;

    /// Keeps `list`, with its documents in the natural order of their names.
    fn set_list(&mut self, list: Self::List, cx: &mut Context<Self>);

    /// The documents that match the open folder, the search, and the filters, in the order of the
    /// page, as indexes in the list.
    fn visible_documents(&self) -> Vec<usize>;

    /// The card of the document at `index` in the list.
    fn card(&self, index: usize, cx: &App) -> DocumentCard;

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
                    Ok(list) if !home.list_state().list_from_change => home.show_list(list, cx),
                    Ok(_) => {}
                    Err(message) => home.list_state_mut().show_error(message),
                }
                cx.notify();
            });
        });
        self.list_state_mut().load_task = Some(task);
    }

    /// Shows `list`. A folder that is gone gives its place to its parent folder.
    fn show_list(&mut self, list: Self::List, cx: &mut Context<Self>) {
        self.set_list(list, cx);
        actions::keep_place(self);
    }

    /// The cards of the page.
    fn cards(&self, cx: &App) -> Vec<DocumentCard> {
        self.visible_documents()
            .into_iter()
            .map(|index| self.card(index, cx))
            .collect()
    }

    /// The paths of the documents that the page shows.
    fn visible_paths(&self) -> Vec<String> {
        let paths = self.document_paths();
        self.visible_documents()
            .into_iter()
            .map(|index| paths[index].to_owned())
            .collect()
    }

    /// The position of the selected document in `visible`.
    fn selected_index(&self, visible: &[usize]) -> Option<usize> {
        let selected = self.list_state().selected.as_deref()?;
        let paths = self.document_paths();
        visible.iter().position(|&index| paths[index] == selected)
    }

    /// Whether `entry` is marked for Cut.
    fn is_cut(&self, entry: &EntryId) -> bool {
        actions::is_cut(self, entry)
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

    /// Selects the document at `path` and clears any inline form when the selection changes.
    fn select_document(&mut self, path: &str, cx: &mut Context<Self>) {
        let state = self.list_state_mut();
        if state.selected.as_deref() != Some(path) {
            state.selected = Some(path.to_owned());
            state.pending = None;
            cx.notify();
        }
    }

    /// Opens `folder`, or the top folder with `""`. Clears the selection and keeps the search.
    fn show_folder(&mut self, folder: String, cx: &mut Context<Self>) {
        let state = self.list_state_mut();
        state.selected = None;
        state.pending = None;
        state.folder = folder;
        state.scroll = UniformListScrollHandle::new();
        cx.notify();
    }

    /// Runs the key that changes `entry`: F2 renames it, Delete or Backspace deletes it, and Mod+X
    /// cuts it. Returns `false` for another key.
    fn edit_with_key(
        &mut self,
        entry: &EntryId,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        actions::edit_with_key(self, entry, event, window, cx)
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

    /// Cancels the inline form and returns the focus to the cards.
    fn cancel_pending(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.list_state_mut();
        // The focus was in the form, which goes away; keep the focus in the cards.
        if state.pending.take().is_some() || state.selected.is_some() {
            window.focus(&state.focus, cx);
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

    /// Copies the selected document into the list clipboard, if any.
    fn copy_selected(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = &self.list_state().selected {
            let entry = cards::document_entry(path);
            self.set_clipboard(false, entry, cx);
        }
    }

    /// Pastes the list clipboard entry into the open folder.
    fn paste_clipboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        actions::paste_clipboard(self, window, cx);
    }

    /// Context menu entries of a document card or folder chip.
    fn row_menu(&self, row: EntryId, cx: &Context<Self>) -> Vec<rubigo::MenuItem> {
        actions::row_menu(self, row, cx)
    }

    /// Context menu entries of empty space between the cards.
    fn empty_menu(&self, cx: &Context<Self>) -> Vec<rubigo::MenuItem> {
        actions::empty_menu(self, cx)
    }

    /// Context menu entries of the chip of the top folder. They work in the top folder, also when
    /// another folder is open.
    fn top_folder_menu(&self, cx: &Context<Self>) -> Vec<rubigo::MenuItem> {
        actions::top_folder_menu(self, cx)
    }
}
