//! The navigation rail on the far left of a desktop window: the game, then Build with its pages
//! or Atlas, then Database and Overlay, and the app buttons at the bottom.
//!
//! The user can collapse the rail to its icons ([`expanded`]).
//!
//! Each tool keeps its open document, undo history, and home page while another page shows.

pub(crate) mod expanded;
mod games;
pub(crate) mod menu;
mod page;
mod pages;
#[cfg(test)]
mod tests;
mod update_button;

use gpui::{App, IntoElement, Pixels, Role, WeakEntity, div, prelude::*, px};
use pob_core::Game;
use rubigo::{IconName, Theme};

pub use page::Page;
pub(crate) use pages::with_tooltip;
pub(super) use update_button::UpdateButton;

use crate::app::DesktopApp;
use crate::header::game_metadata::GAMES;
use crate::widgets::colors;

/// Width of the rail with the names.
const EXPANDED_WIDTH_PX: f32 = 172.;
/// Width of the rail with only the icons. The icons of the tools stay where they are.
const COLLAPSED_WIDTH_PX: f32 = 54.;

/// Width of the rail.
pub(crate) fn width(cx: &App) -> Pixels {
    px(if expanded::is_expanded(cx) {
        EXPANDED_WIDTH_PX
    } else {
        COLLAPSED_WIDTH_PX
    })
}

const DIRTY_DOT_PX: f32 = 7.;

/// Top-level workspace tools available in every desktop window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ToolId {
    /// Character build planner (passive tree, skills, items, calcs, builds library).
    #[default]
    Builds,
    /// Atlas passive tree planner.
    Atlas,
}

/// What a window shows beside the rail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// A tool with its document.
    Tool(ToolId),
    /// The database of the game.
    Database,
    /// The settings of the in-game overlay.
    Overlay,
}

impl View {
    /// The tool that shows.
    #[must_use]
    pub const fn tool(self) -> Option<ToolId> {
        match self {
            Self::Tool(tool) => Some(tool),
            Self::Database | Self::Overlay => None,
        }
    }
}

impl ToolId {
    /// Every tool, in rail order.
    pub const ALL: [Self; 2] = [Self::Builds, Self::Atlas];

    /// The label of the tool on the rail.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Builds => "Build",
            Self::Atlas => "Atlas",
        }
    }

    /// Context menu label for opening this tool's home page.
    #[must_use]
    pub const fn home_label(self) -> &'static str {
        match self {
            Self::Builds => "All builds",
            Self::Atlas => "All atlas trees",
        }
    }

    /// Context menu label for creating a new document in this tool.
    #[must_use]
    pub const fn new_document_label(self) -> &'static str {
        match self {
            Self::Builds => "New build",
            Self::Atlas => "New atlas tree",
        }
    }

    /// Lucide icon rendered for this tool on the rail.
    #[must_use]
    pub const fn icon(self) -> IconName {
        match self {
            Self::Builds => IconName::FolderOpen,
            Self::Atlas => IconName::Compass,
        }
    }

    /// The element ID and debug selector of the tool on the rail.
    const fn rail_id(self) -> &'static str {
        match self {
            Self::Builds => "rail-item-build",
            Self::Atlas => Page::Atlas.debug_id(),
        }
    }

    /// Debug selector for this tool's unsaved-changes dot on the rail.
    #[must_use]
    pub const fn dirty_debug_id(self) -> &'static str {
        match self {
            Self::Builds => "rail-dirty-builds",
            Self::Atlas => "rail-dirty-atlas",
        }
    }

    const fn menu_id(self) -> &'static str {
        match self {
            Self::Builds => "rail-menu-builds",
            Self::Atlas => "rail-menu-atlas",
        }
    }
}

/// What the rail shows.
pub(super) struct RailState<'a> {
    /// The game of the window.
    pub game: Game,
    /// Whether each game of [`GAMES`] has a document with unsaved changes.
    pub dirty_games: [bool; GAMES.len()],
    /// The open page. An open page that is not on the rail selects none.
    pub active: Option<Page>,
    /// The open tool. The database and the overlay have none.
    pub tool: Option<ToolId>,
    /// Whether the open build has unsaved changes.
    pub builds_dirty: bool,
    /// Whether the open atlas tree has unsaved changes.
    pub atlas_dirty: bool,
    /// The update that waits for the user.
    pub update: Option<&'a UpdateButton>,
    /// Whether the rail shows the names, or only the icons.
    pub expanded: bool,
}

/// Renders the rail.
pub(super) fn render_rail(
    state: &RailState<'_>,
    app: &WeakEntity<DesktopApp>,
    cx: &App,
) -> impl IntoElement + use<> {
    let theme = Theme::get(cx);
    div()
        .id("rail")
        .debug_selector(|| "rail".to_owned())
        .role(Role::Navigation)
        .aria_label("Pages")
        .flex()
        .flex_none()
        .flex_col()
        .h_full()
        .w(width(cx))
        .px(px(8.))
        .py(px(10.))
        .gap(px(2.))
        .overflow_y_scroll()
        .bg(theme.colors.background.blend(gpui::black().opacity(0.4)))
        .child(games::render_games(state, app, theme))
        .children(pages::render_pages(state, app, theme))
        .child(div().flex_1())
        .child(pages::render_app_buttons(state, app, theme))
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
