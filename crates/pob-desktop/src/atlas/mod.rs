//! The Atlas tool of a window: the `PoE` 1 Atlas passive tree planner. [`AtlasTool`] holds the
//! [`controller::AtlasController`] of the open atlas tree, the atlas tree window
//! ([`workspace::AtlasWorkspace`]: header, totals sidebar, [`canvas`], and bottom bar), and the
//! Atlas home page while it shows. The tool always has an atlas tree, as Builds always has a
//! build: a new window starts a new unsaved atlas tree when the `PoE` 1 game data loads. While
//! `PoE` 2 is the game of the window, the tool shows [`empty_state`].

mod bottom_bar;
pub mod canvas;
pub mod choice;
pub mod controller;
pub(crate) mod empty_state;
mod header;
pub mod labels;
mod links;
pub mod loadouts;
mod search;
mod sidebar;
#[cfg(test)]
pub(crate) mod tests;
pub mod workspace;

use gpui::{Entity, Subscription};
use rubigo::Select;

use crate::dialogs::unsaved_changes::DirtyDocument;
use crate::home::atlas::AtlasHome;
use crate::rail::ToolId;
use controller::AtlasController;
use labels::document_label;
use workspace::AtlasWorkspace;

/// The Atlas tool state of a window.
pub(crate) struct AtlasTool {
    pub(crate) controller: Entity<AtlasController>,
    pub(crate) workspace: Entity<AtlasWorkspace>,
    /// The game select of the Atlas headers, which switches the game of the window.
    pub(crate) game_select: Entity<Select>,
    /// The Atlas home page while it shows.
    pub(crate) home: Option<(Entity<AtlasHome>, Subscription)>,
}

impl AtlasTool {
    /// Whether the Atlas home page is open.
    pub(crate) const fn is_home_open(&self) -> bool {
        self.home.is_some()
    }

    /// Whether an atlas tree is open in this window.
    pub(crate) fn has_document(&self, cx: &gpui::App) -> bool {
        self.controller.read(cx).has_document()
    }

    /// Whether the open atlas tree has unsaved changes.
    pub(crate) fn is_dirty(&self, cx: &gpui::App) -> bool {
        self.controller.read(cx).is_dirty()
    }

    /// The dirty atlas tree for the unsaved-changes prompt.
    pub(crate) fn dirty_document(&self, cx: &gpui::App) -> Option<DirtyDocument> {
        let controller = self.controller.read(cx);
        controller.is_dirty().then(|| DirtyDocument {
            tool: ToolId::Atlas,
            name: controller.saved_name().map(str::to_owned),
        })
    }

    /// The document of the window title: the open atlas tree. Before the `PoE` 1 game data loads,
    /// the window has none.
    pub(crate) fn title_label(&self, cx: &gpui::App) -> Option<String> {
        let controller = self.controller.read(cx);
        controller
            .has_document()
            .then(|| document_label(controller.saved_name()).to_owned())
    }

    /// The revision of the atlas tree in the quit approval of the window.
    pub(crate) fn quit_revision(&self, cx: &gpui::App) -> u64 {
        self.controller.read(cx).revision()
    }
}
