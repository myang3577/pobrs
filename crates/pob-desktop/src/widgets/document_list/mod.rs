//! Document-agnostic folder and file list widget shared by tool home pages and read-only pickers.
//!
//! Provides path and natural-sort rules, breadcrumb bar with drop targets, keyboard-navigable
//! listbox with drag-and-drop, inline New Folder / Rename / Copy / Delete forms, and context menu
//! builders. Callers supply [`DocumentListLabels`] (such as `"Builds"` / `"build"` or
//! `"Atlas trees"` / `"atlas tree"`) and their own storage callbacks.

mod cells;
pub(crate) mod forms;
pub(crate) mod list;
pub mod menu;
pub mod rules;
#[cfg(test)]
mod rules_tests;

use gpui::{App, Div, ParentElement, SharedString, Styled, div, px};
use rubigo::Theme;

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

/// One visible row rendered by the document list widget.
#[derive(Debug, Clone)]
pub struct DocumentRow {
    /// Folder or document.
    pub kind: EntryKind,
    /// Full relative path.
    pub path: String,
    /// Optional pill badge rendered before the right-hand detail (e.g. `"PoE 1"`).
    pub badge: Option<RowBadge>,
    /// Right-hand detail cells, one for each of [`DocumentListLabels::columns`] (e.g.
    /// `"Level 90 Assassin"`).
    pub details: Vec<SharedString>,
}

/// The pill badge of a [`DocumentRow`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowBadge {
    /// The text of the badge.
    pub text: SharedString,
    /// The colors of the badge while its row is not selected.
    pub tone: BadgeTone,
}

/// The colors of a [`RowBadge`] while its row is not selected. A selected row shows every badge
/// in white.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeTone {
    /// Muted text and the normal border.
    Muted,
    /// Blue text and border.
    Blue,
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

/// Document-specific wording and element-ID prefix for a document list instance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DocumentListLabels {
    /// Prefix for element IDs and debug selectors (e.g. `"builds"`, `"atlas"`).
    pub id_prefix: &'static str,
    /// Display name of the root folder (e.g. `"Builds"`, `"Atlas trees"`).
    pub root_name: &'static str,
    /// Lowercase singular noun (e.g. `"build"`, `"atlas tree"`).
    pub noun_singular: &'static str,
    /// Title-case singular noun (e.g. `"Build"`, `"Atlas Tree"`).
    pub noun_title: &'static str,
    /// Placeholder text shown when the list has no visible rows.
    pub empty_text: &'static str,
    /// Accessible label of the listbox element.
    pub list_aria_label: &'static str,
    /// Optional titled column for [`DocumentRow::badge`] placed between the name and
    /// [`Self::columns`]. When `None`, a row's badge renders inline before its details.
    pub badge_column: Option<ListColumn>,
    /// The titled detail columns after the name (and optional [`Self::badge_column`]). Empty for
    /// a list without a header row, whose details take their own width.
    pub columns: &'static [ListColumn],
}

/// A titled detail column of a document list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ListColumn {
    /// The header of the column.
    pub title: &'static str,
    /// The width of the column in pixels.
    pub width: f32,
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
