//! The Atlas tool of a window: the `PoE` 1 and `PoE` 2 Atlas passive tree planner. [`AtlasTool`]
//! holds the [`controller::AtlasController`] of the open atlas tree, the atlas tree page
//! ([`workspace::AtlasWorkspace`]: the [`canvas`] with its floating tools, and the panel with the
//! search, the points of each tree, the totals, and the `PoE` 2 Atlas Masters), and the Atlas
//! home page while it shows.
//! The tool always has an atlas tree, as Builds always has a build: a new window starts a new
//! unsaved atlas tree when its game data loads. Each game keeps its own open tree.

pub mod canvas;
pub mod choice;
pub mod controller;
mod float;
pub mod labels;
mod links;
pub mod loadouts;
mod masters;
pub(crate) mod panel;
mod search;
mod sidebar;
#[cfg(test)]
pub(crate) mod tests;
mod tools;
pub mod workspace;

use gpui::{Entity, Subscription, actions};
use pob_core::Game;

use crate::dialogs::unsaved_changes::DirtyDocument;
use crate::home::atlas::AtlasHome;
use crate::rail::ToolId;
use controller::AtlasController;
use labels::document_label;
use workspace::AtlasWorkspace;

actions!(
    atlas,
    [
        /// Show or hide the panel at the right of the atlas tree.
        ToggleAtlasPanel,
    ]
);

/// The Atlas tool state of a window.
pub(crate) struct AtlasTool {
    pub(crate) controller: Entity<AtlasController>,
    pub(crate) workspace: Entity<AtlasWorkspace>,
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

    /// The atlas tree of `game` for the unsaved-changes prompt, when it is dirty.
    pub(crate) fn dirty_document(&self, game: Game, cx: &gpui::App) -> Option<DirtyDocument> {
        let controller = self.controller.read(cx);
        let (is_dirty, name) = if controller.game() == game {
            (
                controller.is_dirty(),
                controller.saved_name().map(str::to_owned),
            )
        } else {
            let kept = controller.session().kept_tree()?;
            (kept.is_dirty, kept.name)
        };
        is_dirty.then_some(DirtyDocument {
            game,
            tool: ToolId::Atlas,
            name,
        })
    }

    /// The document of the window title: the open atlas tree. Before the game data loads, the
    /// window has none.
    pub(crate) fn title_label(&self, cx: &gpui::App) -> Option<String> {
        let controller = self.controller.read(cx);
        controller
            .has_document()
            .then(|| document_label(controller.saved_name()).to_owned())
    }

    /// The revision of the atlas trees in the quit approval of the window.
    pub(crate) fn quit_revision(&self, cx: &gpui::App) -> u64 {
        self.controller.read(cx).revision()
    }
}
