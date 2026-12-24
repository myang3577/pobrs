//! Workspace tab registry for `pob-desktop`.
//!
//! Each workspace tab adds a [`TabId`] variant, provides `tabs/<tab>/mod.rs` taking
//! `Entity<SessionController>`, reads views synchronously, runs edits via
//! [`crate::SessionController::run_edit`], queries via [`crate::SessionController::query`], and
//! reports errors via [`crate::SessionController::set_error`].

pub mod agent;
pub mod calcs;
pub mod compare;
pub mod config;
pub mod import;
pub mod items;
pub mod notes;
pub mod party;
pub mod skills;
/// Shell setup of the colocated interaction tests of the tabs.
#[cfg(test)]
#[path = "../../tests/desktop/support/keys.rs"]
pub(crate) mod test_keys;
#[cfg(test)]
pub(crate) mod test_shell;
#[cfg(test)]
#[path = "../../tests/desktop/support/app.rs"]
pub(crate) mod test_support;

use rubigo::IconName;

/// Identifier of a registered workspace tab.
///
/// Only implemented tabs exist as variants so the page rail never shows placeholders.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TabId {
    /// Import/Export Build: build sharing, the build planner export, and game data.
    ImportExport,
    /// Configuration options and custom modifiers.
    Configuration,
    /// Notes of the build.
    Notes,
    /// MCP endpoint status, window session ID, and in-memory agent activity log.
    Agent,
    /// The items: equipment slots, the item pool, the item databases, and the display item.
    Items,
    /// The passive tree.
    Tree,
    /// Socket groups, gems, and Gem Options.
    Skills,
    /// Calculation sections and their breakdowns.
    Calcs,
    /// Buffs and enemy effects from other party members.
    Party,
    /// Other builds side by side with the active build.
    Compare,
}

impl TabId {
    /// The label of the page.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::ImportExport => "Import and export",
            Self::Configuration => "Config",
            Self::Notes => "Notes",
            Self::Agent => "Agent",
            Self::Tree => "Tree",
            Self::Skills => "Skills",
            Self::Items => "Gear",
            Self::Calcs => "Calcs",
            Self::Party => "Party",
            Self::Compare => "Compare",
        }
    }

    /// The icon of the page.
    #[must_use]
    pub const fn icon(self) -> IconName {
        match self {
            Self::ImportExport => IconName::Share2,
            Self::Configuration => IconName::SlidersHorizontal,
            Self::Notes => IconName::StickyNote,
            Self::Agent => IconName::Bot,
            Self::Tree => IconName::Waypoints,
            Self::Skills => IconName::Gem,
            Self::Items => IconName::Shirt,
            Self::Calcs => IconName::Calculator,
            Self::Party => IconName::Users,
            Self::Compare => IconName::GitCompareArrows,
        }
    }

    /// The tab that imports builds (the header import button, and a pasted build code).
    #[must_use]
    pub const fn import_tab() -> Self {
        Self::ImportExport
    }

    /// Chooses the startup tab for the current data load status. Without game data of the active
    /// game, the Import/Export tab opens to show the load error.
    #[must_use]
    pub const fn startup_tab(active_game_loaded: bool) -> Self {
        if active_game_loaded {
            Self::Tree
        } else {
            Self::ImportExport
        }
    }
}

pub mod tree;
