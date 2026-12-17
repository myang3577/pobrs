//! Workspace tab registry for `pob-desktop`.
//!
//! Each workspace tab adds a [`TabId`] variant, provides `tabs/<tab>/mod.rs` taking
//! `Entity<WorkbenchStore>`, reads views synchronously, runs edits via
//! [`crate::WorkbenchStore::run_edit`], queries via [`crate::WorkbenchStore::query`], and
//! reports errors via [`crate::WorkbenchStore::set_error`].

/// Identifier of a registered workspace tab.
///
/// Only implemented tabs exist as variants so the sidebar never shows placeholder buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TabId {
    /// The passive tree.
    Tree,
}

/// A row of tab buttons in the sidebar navigation strip.
pub type TabRow = &'static [TabId];

impl TabId {
    /// Tab rows shown in the sidebar tab strip, in upstream `Build.lua` order.
    #[must_use]
    pub const fn rows() -> &'static [TabRow] {
        &[&[Self::Tree]]
    }

    /// Display label of this tab in the sidebar tab strip.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Tree => "Tree",
        }
    }

    /// Resolves a `Ctrl/Cmd+1..=7` shortcut index (`1..=7`) to its tab when registered.
    #[must_use]
    pub const fn from_shortcut_number(number: u8) -> Option<Self> {
        match number {
            1 => Some(Self::Tree),
            _ => None,
        }
    }

    /// Returns the Import/Export tab when registered.
    #[must_use]
    pub const fn import_tab() -> Option<Self> {
        None
    }

    /// Chooses the startup tab for the current data load status.
    #[must_use]
    pub const fn startup_tab(active_game_loaded: bool) -> Option<Self> {
        if active_game_loaded {
            Some(Self::Tree)
        } else {
            None
        }
    }
}

pub mod tree;
