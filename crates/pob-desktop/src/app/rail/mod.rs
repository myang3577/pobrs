//! The two rails on the far left of a desktop window: the games, and the pages of the open game.
//!
//! The game rail never moves. The page rail shows an icon and a name for each page, and expands
//! to a side panel with counts. Each tool keeps its open document, undo history, and home page
//! while another page shows.

mod games;
pub(crate) mod menu;
mod page;
mod pages;
#[cfg(test)]
mod tests;
mod update_button;

use gpui::{IntoElement, div, prelude::*, px};
use rubigo::IconName;

pub(super) use games::{GameRailState, render_game_rail};
pub use page::Page;
pub(super) use pages::{PageRailState, render_page_rail};
pub(super) use update_button::UpdateButton;

use crate::widgets::colors;

/// Width of the game rail in pixels.
pub const GAME_RAIL_WIDTH_PX: f32 = 58.;
/// Width of the page rail in pixels.
pub const PAGE_RAIL_WIDTH_PX: f32 = 78.;
/// Width of the page rail in pixels while it is expanded to a side panel.
pub const EXPANDED_PAGE_RAIL_WIDTH_PX: f32 = 190.;

const DIRTY_DOT_PX: f32 = 7.;

/// Top-level workspace tools available in every desktop window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ToolId {
    /// Character build planner (passive tree, skills, items, calcs, builds library).
    #[default]
    Builds,
    /// Atlas passive tree planner.
    Atlas,
    /// Item crafting. It has one item for each game and no saved documents.
    Crafting,
}

impl ToolId {
    /// Every tool, in rail order.
    pub const ALL: [Self; 3] = [Self::Builds, Self::Atlas, Self::Crafting];

    /// Short rail label for this tool.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Builds => "Builds",
            Self::Atlas => "Atlas",
            Self::Crafting => "Crafting",
        }
    }

    /// Context menu label for what Mod+O opens in this tool: its home page, or the base picker.
    #[must_use]
    pub const fn home_label(self) -> &'static str {
        match self {
            Self::Builds => "Builds home",
            Self::Atlas => "Atlas home",
            Self::Crafting => "Choose a base",
        }
    }

    /// Context menu icon of the entry with [`Self::home_label`].
    const fn home_icon(self) -> IconName {
        match self {
            Self::Builds | Self::Atlas => IconName::FolderOpen,
            Self::Crafting => IconName::Shirt,
        }
    }

    /// Context menu label for creating a new document in this tool.
    #[must_use]
    pub const fn new_document_label(self) -> &'static str {
        match self {
            Self::Builds => "New build",
            Self::Atlas => "New atlas tree",
            Self::Crafting => "New item",
        }
    }

    /// Lucide icon rendered for this tool on the rail.
    #[must_use]
    pub const fn icon(self) -> IconName {
        match self {
            Self::Builds => IconName::FolderOpen,
            Self::Atlas => IconName::Compass,
            Self::Crafting => IconName::Hammer,
        }
    }

    /// Debug selector for this tool's unsaved-changes dot on the rail.
    #[must_use]
    pub const fn dirty_debug_id(self) -> &'static str {
        match self {
            Self::Builds => "rail-dirty-builds",
            Self::Atlas => "rail-dirty-atlas",
            Self::Crafting => "rail-dirty-crafting",
        }
    }

    const fn menu_id(self) -> &'static str {
        match self {
            Self::Builds => "rail-menu-builds",
            Self::Atlas => "rail-menu-atlas",
            Self::Crafting => "rail-menu-crafting",
        }
    }
}

/// The dot of a document with unsaved changes, at the top right of its positioned parent.
fn dirty_dot(selector: &'static str) -> impl IntoElement {
    div()
        .debug_selector(move || selector.to_owned())
        .absolute()
        .top(px(-2.))
        .right(px(-6.))
        .size(px(DIRTY_DOT_PX))
        .rounded_full()
        .bg(colors::warn())
}
