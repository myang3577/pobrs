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
#[path = "../../tests/support/keys.rs"]
pub(crate) mod test_keys;
#[cfg(test)]
pub(crate) mod test_shell;
#[cfg(test)]
#[path = "../../tests/support/mod.rs"]
pub(crate) mod test_support;

/// Identifier of a registered workspace tab.
///
/// Only implemented tabs exist as variants so the sidebar never shows placeholder buttons.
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

/// A row of tab buttons in the sidebar navigation strip.
pub type TabRow = &'static [TabId];

impl TabId {
    /// Tab rows shown in the sidebar tab strip, in upstream `Build.lua` order with Agent after
    /// Notes.
    #[must_use]
    pub const fn rows() -> &'static [TabRow] {
        &[
            &[
                Self::ImportExport,
                Self::Notes,
                Self::Agent,
                Self::Configuration,
            ],
            &[Self::Tree, Self::Skills, Self::Items, Self::Calcs],
            &[Self::Party, Self::Compare],
        ]
    }

    /// Display label of this tab in the sidebar tab strip.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::ImportExport => "Import/Export Build",
            Self::Configuration => "Configuration",
            Self::Notes => "Notes",
            Self::Agent => "Agent",
            Self::Tree => "Tree",
            Self::Skills => "Skills",
            Self::Items => "Items",
            Self::Calcs => "Calcs",
            Self::Party => "Party",
            Self::Compare => "Compare",
        }
    }

    /// Resolves a `Ctrl+1..=8` shortcut index (`1..=8`) to its tab when registered.
    #[must_use]
    pub const fn from_shortcut_number(number: u8) -> Option<Self> {
        match number {
            1 => Some(Self::Tree),
            2 => Some(Self::Skills),
            3 => Some(Self::Items),
            4 => Some(Self::Calcs),
            5 => Some(Self::Configuration),
            6 => Some(Self::Notes),
            7 => Some(Self::Party),
            8 => Some(Self::Agent),
            _ => None,
        }
    }

    /// The tab that imports builds (`Ctrl+I` and the header import button).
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
