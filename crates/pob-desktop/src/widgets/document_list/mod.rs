//! What the tool home pages and the read-only pickers of saved documents share.
//!
//! Provides path and natural-sort rules, the breadcrumb bar and list of a picker, inline New
//! Folder / Rename / Copy / Delete forms, and context menu builders. Callers supply
//! [`DocumentListLabels`] (such as `"Builds"` / `"build"` or `"Atlas trees"` / `"atlas tree"`) and
//! their own storage callbacks.

pub(crate) mod forms;
pub(crate) mod list;
pub mod menu;
pub mod rules;
#[cfg(test)]
mod rules_tests;

use gpui::{App, Div, ParentElement, SharedString, Styled, div, px};
use rubigo::{IconName, Theme};

use crate::widgets::colors;

/// Whether a row in a document list is a document or a folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntryKind {
    /// A saved document (such as a build or an atlas tree).
    Document,
    /// A folder containing documents or subfolders.
    Folder,
}

/// Stable identity of one row in a document list.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EntryId {
    /// Whether this entry is a document or a folder.
    pub kind: EntryKind,
    /// Full relative path (`"Boss/Uber"` or `"Boss"`).
    pub path: String,
}

/// One row of the read-only picker.
#[derive(Debug, Clone)]
pub struct DocumentRow {
    /// Folder or document.
    pub kind: EntryKind,
    /// Full relative path.
    pub path: String,
    /// The game of the document, such as `PoE 1`.
    pub badge: Option<&'static str>,
    /// The text at the right, such as `Level 90 Assassin`.
    pub detail: SharedString,
}

impl DocumentRow {
    /// Selection handle for this row.
    #[must_use]
    pub fn id(&self) -> EntryId {
        EntryId {
            kind: self.kind,
            path: self.path.clone(),
        }
    }
}

/// The wording, the icon, and the element-ID prefix of a kind of saved document.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DocumentListLabels {
    /// Prefix for element IDs and debug selectors (e.g. `"builds"`, `"atlas"`).
    pub id_prefix: &'static str,
    /// Display name of the root folder (e.g. `"Builds"`, `"Atlas trees"`).
    pub root_name: &'static str,
    /// Lowercase singular noun (e.g. `"build"`, `"atlas tree"`).
    pub noun_singular: &'static str,
    /// Lowercase plural noun (e.g. `"builds"`, `"atlas trees"`).
    pub noun_plural: &'static str,
    /// Title-case singular noun (e.g. `"Build"`, `"Atlas Tree"`).
    pub noun_title: &'static str,
    /// What to do in a library without documents.
    pub empty_library_help: &'static str,
    /// The icon of a page without documents.
    pub icon: IconName,
    /// Accessible label of the listbox element.
    pub list_aria_label: &'static str,
}

/// Status or error banner shown above a document list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListBanner {
    /// `true` for red error border/text, `false` for green info status.
    pub is_error: bool,
    /// Banner message.
    pub message: String,
}

/// Whether the internal list clipboard holds a copy or a cut entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardMode {
    /// Paste duplicates the entry into the open folder.
    Copy,
    /// Paste moves the entry into the open folder.
    Cut,
}

/// Internal clipboard entry for copy/cut/paste inside a document list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListClipboard {
    /// Copy or cut.
    pub mode: ClipboardMode,
    /// Entry marked in the clipboard.
    pub entry: EntryId,
}

/// Renders a status or error [`ListBanner`].
#[must_use]
pub fn render_banner(banner: &ListBanner, cx: &App) -> Div {
    let theme = Theme::get(cx);
    let color = if banner.is_error {
        theme.colors.danger
    } else {
        colors::ok()
    };
    div()
        .px(px(10.))
        .py(px(6.))
        .border_1()
        .border_color(color)
        .text_size(theme.text.compact)
        .text_color(color)
        .child(banner.message.clone())
}
