//! Placeholder Atlas tool rendered until the real Atlas workspace and home page land.

use gpui::{AnyElement, App, FontWeight, IntoElement, div, prelude::*, px};
use rubigo::Theme;

use super::ToolId;
use crate::dialogs::unsaved_changes::DirtyDocument;

/// Placeholder document slot; always `None` outside tests until the real Atlas controller lands.
#[derive(Debug, Clone)]
struct AtlasDoc {
    name: Option<String>,
    dirty: bool,
    revision: u64,
    #[cfg(test)]
    save_succeeds: bool,
    #[cfg(test)]
    saves: usize,
}

/// Placeholder state for the Atlas tool slot in [`crate::DesktopApp`].
///
/// Always clean and has no document outside unit tests.
#[derive(Debug)]
pub(crate) struct AtlasTool {
    home_open: bool,
    doc: Option<AtlasDoc>,
}

impl Default for AtlasTool {
    fn default() -> Self {
        Self::new()
    }
}

impl AtlasTool {
    /// Creates a clean placeholder Atlas tool starting on its home page.
    #[must_use]
    pub(crate) const fn new() -> Self {
        Self {
            home_open: true,
            doc: None,
        }
    }

    /// Whether the Atlas home page is currently shown.
    #[must_use]
    pub(crate) const fn is_home_open(&self) -> bool {
        self.home_open
    }

    /// Whether an Atlas document is open in this window.
    #[must_use]
    pub(crate) const fn has_document(&self) -> bool {
        self.doc.is_some()
    }

    /// Opens the Atlas home page.
    pub(crate) const fn open_home(&mut self) {
        self.home_open = true;
    }

    /// Closes the Atlas home page when a document is open.
    pub(crate) const fn close_home(&mut self) {
        if self.has_document() {
            self.home_open = false;
        }
    }

    /// Opens Atlas home, or returns to the open document if home is already shown and a document
    /// is open.
    pub(crate) const fn toggle_home(&mut self) {
        self.home_open = !(self.home_open && self.has_document());
    }

    /// Whether the Atlas document has unsaved edits.
    #[must_use]
    pub(crate) const fn is_dirty(&self) -> bool {
        match &self.doc {
            Some(doc) => doc.dirty,
            None => false,
        }
    }

    /// Whether closing the window would lose unsaved Atlas work.
    #[must_use]
    pub(crate) const fn has_unsaved_work(&self) -> bool {
        self.is_dirty()
    }

    /// Descriptor of the dirty Atlas document for the combined unsaved-changes modal.
    #[must_use]
    pub(crate) fn dirty_document(&self) -> Option<DirtyDocument> {
        self.doc
            .as_ref()
            .filter(|doc| doc.dirty)
            .map(|doc| DirtyDocument {
                tool: ToolId::Atlas,
                name: doc.name.clone(),
            })
    }

    /// Document label shown in the window and tab title when Atlas is active.
    #[must_use]
    pub(crate) fn title_label(&self) -> String {
        self.doc.as_ref().map_or_else(
            || "Atlas trees".to_owned(),
            |doc| {
                doc.name
                    .clone()
                    .unwrap_or_else(|| "New atlas tree".to_owned())
            },
        )
    }

    /// Revision included in window `QuitRevision` so edits after quit approval re-prompt.
    #[must_use]
    pub(crate) const fn quit_revision(&self) -> u64 {
        match &self.doc {
            Some(doc) => doc.revision,
            None => 0,
        }
    }

    /// Saves the Atlas document during a multi-tool close or quit guard.
    pub(crate) const fn save_for_guard(&mut self) -> bool {
        if let Some(doc) = &mut self.doc {
            #[cfg(test)]
            if !doc.save_succeeds {
                return false;
            }
            doc.dirty = false;
            doc.revision += 1;
            #[cfg(test)]
            {
                doc.saves += 1;
            }
        }
        true
    }

    /// Installs a test-only Atlas document to exercise dirty dots, multi-tool close/quit prompts,
    /// and window titles.
    #[cfg(test)]
    pub(crate) fn set_test_doc(&mut self, name: Option<String>, dirty: bool) {
        let next_revision = self.quit_revision() + 1;
        self.doc = Some(AtlasDoc {
            name,
            dirty,
            revision: next_revision,
            save_succeeds: true,
            saves: 0,
        });
    }

    /// Marks the test-only Atlas document dirty and bumps its quit revision.
    #[cfg(test)]
    pub(crate) fn mark_test_dirty(&mut self) {
        if let Some(doc) = &mut self.doc {
            doc.dirty = true;
            doc.revision += 1;
        }
    }

    /// Number of guard saves performed on the test-only Atlas document.
    #[cfg(test)]
    #[must_use]
    pub(crate) const fn test_save_count(&self) -> usize {
        match &self.doc {
            Some(doc) => doc.saves,
            None => 0,
        }
    }

    /// Renders the placeholder Atlas page.
    #[must_use]
    pub(crate) fn render(cx: &App) -> AnyElement {
        let theme = Theme::get(cx);
        div()
            .debug_selector(|| "atlas-placeholder".to_owned())
            .flex()
            .flex_1()
            .flex_col()
            .min_w_0()
            .min_h_0()
            .bg(theme.colors.background)
            .p(px(24.))
            .gap(px(8.))
            .child(
                div()
                    .debug_selector(|| "atlas-placeholder-title".to_owned())
                    .text_size(theme.text.title)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.colors.text)
                    .child("Atlas trees"),
            )
            .child(
                div()
                    .debug_selector(|| "atlas-placeholder-body".to_owned())
                    .text_size(theme.text.size)
                    .text_color(theme.colors.text_muted)
                    .child("Atlas trees are coming in this stack."),
            )
            .into_any_element()
    }
}
