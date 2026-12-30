//! The pages of a game: the entries of the rail, their order, and their keys.

use gpui::{Hsla, SharedString, rgb};
use rubigo::IconName;

use super::ToolId;
use crate::tabs::TabId;
use crate::widgets::context_menu::mod_key;

/// The keys that select the pages of the build and the atlas tree: Cmd and a digit on macOS, and
/// Ctrl and a digit elsewhere.
const PAGE_KEYS: [&str; 9] = if cfg!(target_os = "macos") {
    [
        "cmd-1", "cmd-2", "cmd-3", "cmd-4", "cmd-5", "cmd-6", "cmd-7", "cmd-8", "cmd-9",
    ]
} else {
    [
        "ctrl-1", "ctrl-2", "ctrl-3", "ctrl-4", "ctrl-5", "ctrl-6", "ctrl-7", "ctrl-8", "ctrl-9",
    ]
};

/// A page of the rail.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Page {
    /// The library of the saved builds.
    Builds,
    /// The atlas tree, or the library of the atlas trees.
    Atlas,
    /// The database of the game: its gems, items, passives, and more.
    Database,
    /// The settings of the in-game overlay. Linux has no overlay, see [`Page::OVERLAY`].
    Overlay,
    /// A tab of the open build.
    Tab(TabId),
}

impl Page {
    /// The pages of the open build in rail order. A line divides the groups.
    pub const BUILD_GROUPS: [&'static [Self]; 2] = [
        &[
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

    /// The page of the overlay on the systems that have one.
    pub const OVERLAY: Option<Self> = if cfg!(any(target_os = "macos", target_os = "windows")) {
        Some(Self::Overlay)
    } else {
        None
    };

    /// The pages: those of the open build, the atlas tree, the database, the overlay, and the
    /// library of the builds.
    pub fn all() -> impl Iterator<Item = Self> {
        Self::BUILD_GROUPS
            .into_iter()
            .flatten()
            .copied()
            .chain([Self::Atlas, Self::Database])
            .chain(Self::OVERLAY)
            .chain([Self::Builds])
    }

    /// The label on the rail.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Builds => "All builds",
            Self::Atlas => ToolId::Atlas.label(),
            Self::Database => "Database",
            Self::Overlay => "Overlay",
            Self::Tab(tab) => tab.label(),
        }
    }

    /// The icon on the rail.
    #[must_use]
    pub const fn icon(self) -> IconName {
        match self {
            Self::Builds => ToolId::Builds.icon(),
            Self::Atlas => ToolId::Atlas.icon(),
            Self::Database => IconName::BookOpen,
            Self::Overlay => IconName::PictureInPicture2,
            Self::Tab(tab) => tab.icon(),
        }
    }

    /// The color of the icon, which lets the user find the page without reading.
    #[must_use]
    pub fn hue(self) -> Hsla {
        rgb(match self {
            Self::Builds | Self::Tab(TabId::Configuration) => 0x00f2_7f92,
            Self::Atlas | Self::Tab(TabId::Calcs) => 0x007e_aefc,
            Self::Tab(TabId::Tree | TabId::Party) => 0x0069_cf8f,
            Self::Tab(TabId::Items | TabId::Notes) => 0x00f0_a35e,
            Self::Overlay | Self::Tab(TabId::Skills) => 0x005f_d0cf,
            Self::Database => 0x00c4_a1f5,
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
            Self::Database => "rail-item-database",
            Self::Overlay => "rail-item-overlay",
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

    /// The page at `position` of [`Page::all`], from 0.
    #[must_use]
    pub fn at(position: usize) -> Option<Self> {
        Self::all().nth(position)
    }

    /// The key that selects the page. The database, the overlay, and the library have none: the
    /// digits are in use, and Open shows the library.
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
