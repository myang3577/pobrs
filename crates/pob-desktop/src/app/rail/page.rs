//! The pages of a game: the entries of the page rail and their order.

use gpui::{Hsla, SharedString, rgb};
use rubigo::IconName;

use super::ToolId;
use crate::tabs::TabId;
use crate::widgets::context_menu::mod_key;

/// The keys that select the first pages of the rail: Cmd and a digit on macOS, and Ctrl and a
/// digit elsewhere.
const PAGE_KEYS: [&str; 9] = if cfg!(target_os = "macos") {
    [
        "cmd-1", "cmd-2", "cmd-3", "cmd-4", "cmd-5", "cmd-6", "cmd-7", "cmd-8", "cmd-9",
    ]
} else {
    [
        "ctrl-1", "ctrl-2", "ctrl-3", "ctrl-4", "ctrl-5", "ctrl-6", "ctrl-7", "ctrl-8", "ctrl-9",
    ]
};

/// A page of the page rail.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Page {
    /// The library of the saved builds.
    Builds,
    /// The atlas tree, or the library of the atlas trees.
    Atlas,
    /// The item that the user crafts.
    Crafting,
    /// A tab of the open build.
    Tab(TabId),
}

impl Page {
    /// The pages in rail order. A line divides the groups.
    pub const GROUPS: [&'static [Self]; 3] = [
        &[Self::Builds, Self::Atlas, Self::Crafting],
        &[
            Self::Tab(TabId::Overview),
            Self::Tab(TabId::Tree),
            Self::Tab(TabId::Items),
            Self::Tab(TabId::Skills),
            Self::Tab(TabId::Configuration),
            Self::Tab(TabId::Calcs),
        ],
        &[
            Self::Tab(TabId::Compare),
            Self::Tab(TabId::Party),
            Self::Tab(TabId::Notes),
        ],
    ];

    /// The pages in rail order.
    pub fn all() -> impl Iterator<Item = Self> {
        Self::GROUPS.into_iter().flatten().copied()
    }

    /// The label on the rail.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Builds => ToolId::Builds.label(),
            Self::Atlas => ToolId::Atlas.label(),
            Self::Crafting => ToolId::Crafting.label(),
            Self::Tab(tab) => tab.label(),
        }
    }

    /// The icon on the rail.
    #[must_use]
    pub const fn icon(self) -> IconName {
        match self {
            Self::Builds => ToolId::Builds.icon(),
            Self::Atlas => ToolId::Atlas.icon(),
            Self::Crafting => ToolId::Crafting.icon(),
            Self::Tab(tab) => tab.icon(),
        }
    }

    /// The color of the icon, which lets the user find the page without reading.
    #[must_use]
    pub fn hue(self) -> Hsla {
        rgb(match self {
            Self::Builds | Self::Tab(TabId::Configuration) => 0x00f2_7f92,
            Self::Atlas | Self::Tab(TabId::Calcs) => 0x007e_aefc,
            Self::Crafting | Self::Tab(TabId::Overview) => 0x00f2_c14e,
            Self::Tab(TabId::Tree | TabId::Party) => 0x0069_cf8f,
            Self::Tab(TabId::Items | TabId::Notes) => 0x00f0_a35e,
            Self::Tab(TabId::Skills) => 0x005f_d0cf,
            Self::Tab(TabId::Compare) => 0x009f_b4cf,
        })
        .into()
    }

    /// The element ID and debug selector of the rail entry.
    #[must_use]
    pub const fn debug_id(self) -> &'static str {
        match self {
            Self::Builds => "rail-item-builds",
            Self::Atlas => "rail-item-atlas",
            Self::Crafting => "rail-item-crafting",
            Self::Tab(TabId::Overview) => "rail-item-overview",
            Self::Tab(TabId::Tree) => "rail-item-tree",
            Self::Tab(TabId::Items) => "rail-item-gear",
            Self::Tab(TabId::Skills) => "rail-item-skills",
            Self::Tab(TabId::Configuration) => "rail-item-config",
            Self::Tab(TabId::Calcs) => "rail-item-calcs",
            Self::Tab(TabId::Compare) => "rail-item-compare",
            Self::Tab(TabId::Party) => "rail-item-party",
            Self::Tab(TabId::Notes) => "rail-item-notes",
        }
    }

    /// The tool whose home and documents the entry opens. A tab of the build has none.
    #[must_use]
    pub const fn tool(self) -> Option<ToolId> {
        match self {
            Self::Builds => Some(ToolId::Builds),
            Self::Atlas => Some(ToolId::Atlas),
            Self::Crafting => Some(ToolId::Crafting),
            Self::Tab(_) => None,
        }
    }

    /// The page at `position` of the rail, from 0.
    #[must_use]
    pub fn at(position: usize) -> Option<Self> {
        Self::all().nth(position)
    }

    /// The key that selects the page. The pages after the ninth have none.
    #[must_use]
    pub fn keystroke(self) -> Option<&'static str> {
        let position = Self::all().position(|page| page == self)?;
        PAGE_KEYS.get(position).copied()
    }

    /// The key of the page as the user reads it, for example `⌘3`.
    #[must_use]
    pub fn shortcut(self) -> Option<SharedString> {
        let (_, digit) = self.keystroke()?.rsplit_once('-')?;
        Some(mod_key(digit))
    }

    /// The label and the key of the page.
    #[must_use]
    pub fn tooltip(self) -> SharedString {
        self.shortcut().map_or_else(
            || self.label().into(),
            |shortcut| format!("{} {shortcut}", self.label()).into(),
        )
    }
}
