//! Workspace tab registry for `pob-desktop`.
//!
//! Each workspace tab adds a [`TabId`] variant, provides `tabs/<tab>/mod.rs` taking
//! `Entity<SessionController>`, reads views synchronously, runs edits via
//! [`crate::SessionController::run_edit`], queries via [`crate::SessionController::query`], and
//! reports errors via [`crate::SessionController::set_error`].

pub mod calcs;
pub mod compare;
pub mod config;
pub mod craft;
pub mod items;
pub mod notes;
pub mod overview;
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
    /// The damage, the survival, and the problems of the build.
    Overview,
    /// Configuration options and custom modifiers.
    Configuration,
    /// Notes of the build.
    Notes,
    /// The gear: the equipment slots, the items of the build, the upgrades of a slot, and the item
    /// editor.
    Items,
    /// Crafting methods, modifier pools, and the item that the user crafts.
    Craft,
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
            Self::Overview => "Overview",
            Self::Configuration => "Config",
            Self::Notes => "Notes",
            Self::Tree => "Tree",
            Self::Skills => "Skills",
            Self::Items => "Gear",
            Self::Craft => "Craft",
            Self::Calcs => "Calcs",
            Self::Party => "Party",
            Self::Compare => "Compare",
        }
    }

    /// The icon of the page.
    #[must_use]
    pub const fn icon(self) -> IconName {
        match self {
            Self::Overview => IconName::LayoutDashboard,
            Self::Configuration => IconName::SlidersHorizontal,
            Self::Notes => IconName::StickyNote,
            Self::Tree => IconName::Waypoints,
            Self::Skills => IconName::Gem,
            Self::Items => IconName::Shirt,
            Self::Craft => IconName::Hammer,
            Self::Calcs => IconName::Calculator,
            Self::Party => IconName::Users,
            Self::Compare => IconName::GitCompareArrows,
        }
    }
}

pub mod tree;
