//! Vertical tool rail on the far left of a desktop window.
//!
//! Switches between tools in the same window while preserving each tool's open document, undo
//! history, and home/document view state. Clicking the active tool toggles its home page.

pub(crate) mod atlas_placeholder;
pub(crate) mod menu;
#[cfg(test)]
mod tests;

use gpui::{App, IntoElement, SharedString, WeakEntity, div, prelude::*, px};
use rubigo::{Icon, IconName, TextTooltip, Theme};

use crate::app::DesktopApp;
use crate::widgets::colors;
use crate::widgets::context_menu::{mod_key, object_menu};

/// Width of the vertical tool rail in pixels.
pub const RAIL_WIDTH_PX: f32 = 64.;

const RAIL_ICON_PX: f32 = 20.;
const RAIL_LABEL_PX: f32 = 11.;
const ACTIVE_BAR_PX: f32 = 2.;
const DIRTY_DOT_PX: f32 = 6.;

/// Top-level workspace tools available in every desktop window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ToolId {
    /// Character build planner (passive tree, skills, items, calcs, builds library).
    #[default]
    Builds,
    /// Atlas passive tree planner.
    Atlas,
}

impl ToolId {
    /// Every tool shown on the rail, in top-to-bottom order.
    pub const ALL: [Self; 2] = [Self::Builds, Self::Atlas];

    /// Short rail label for this tool.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Builds => "Builds",
            Self::Atlas => "Atlas",
        }
    }

    /// Context menu label for opening this tool's home page.
    #[must_use]
    pub const fn home_label(self) -> &'static str {
        match self {
            Self::Builds => "Builds home",
            Self::Atlas => "Atlas home",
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
            Self::Builds => IconName::Swords,
            Self::Atlas => IconName::Compass,
        }
    }

    /// Digit key combined with `Mod` (`⌘` on macOS, `Ctrl+` elsewhere) to select this tool.
    #[must_use]
    pub const fn shortcut_key(self) -> &'static str {
        match self {
            Self::Builds => "1",
            Self::Atlas => "2",
        }
    }

    /// Tooltip showing the tool name and its keyboard shortcut.
    #[must_use]
    pub fn tooltip(self) -> SharedString {
        format!("{} {}", self.label(), mod_key(self.shortcut_key())).into()
    }

    /// Stable element ID and debug selector for this rail item.
    #[must_use]
    pub const fn debug_id(self) -> &'static str {
        match self {
            Self::Builds => "rail-item-builds",
            Self::Atlas => "rail-item-atlas",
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

/// Renders the 64 px vertical tool rail alongside the active tool area.
#[must_use]
pub(crate) fn render_tool_rail(
    active_tool: ToolId,
    builds_dirty: bool,
    atlas_dirty: bool,
    app: &WeakEntity<DesktopApp>,
    cx: &App,
) -> impl IntoElement {
    let theme = Theme::get(cx);
    div()
        .debug_selector(|| "tool-rail".to_owned())
        .flex()
        .flex_none()
        .flex_col()
        .w(px(RAIL_WIDTH_PX))
        .bg(theme.colors.surface)
        .border_r_1()
        .border_color(theme.colors.hairline)
        .py(px(6.))
        .gap(px(4.))
        .children(ToolId::ALL.into_iter().map(|tool| {
            let active = tool == active_tool;
            let dirty = match tool {
                ToolId::Builds => builds_dirty,
                ToolId::Atlas => atlas_dirty,
            };
            render_rail_item(tool, active, dirty, app, cx)
        }))
}

fn render_rail_item(
    tool: ToolId,
    active: bool,
    dirty: bool,
    app: &WeakEntity<DesktopApp>,
    cx: &App,
) -> impl IntoElement {
    let theme = Theme::get(cx);
    let gold = colors::warn();
    let icon_color = if active {
        gold
    } else {
        theme.colors.text_muted
    };
    let label_color = if active {
        theme.colors.text
    } else {
        theme.colors.text_muted
    };
    let tooltip_text = tool.tooltip();
    let click_app = app.clone();
    let menu_app = app.clone();

    let button = div()
        .id(tool.debug_id())
        .debug_selector(move || tool.debug_id().to_owned())
        .relative()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .w_full()
        .py(px(8.))
        .gap(px(4.))
        .cursor_pointer()
        .hover(|style| style.bg(theme.controls.button.bg.hover))
        .tooltip(move |_, cx| {
            let text = tooltip_text.clone();
            cx.new(|_| TextTooltip(text)).into()
        })
        .on_click(move |_, window, cx| {
            let _ = click_app.update(cx, |app, cx| {
                app.click_rail_tool(tool, window, cx);
            });
        })
        .when(active, |el| {
            el.child(
                div()
                    .debug_selector(move || format!("{}-active-bar", tool.debug_id()))
                    .absolute()
                    .left_0()
                    .top(px(6.))
                    .bottom(px(6.))
                    .w(px(ACTIVE_BAR_PX))
                    .bg(gold),
            )
        })
        .child(
            div()
                .relative()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    Icon::new(tool.icon())
                        .size(px(RAIL_ICON_PX))
                        .color(icon_color),
                )
                .when(dirty, |icon_box| {
                    icon_box.child(
                        div()
                            .debug_selector(move || tool.dirty_debug_id().to_owned())
                            .absolute()
                            .top(px(-2.))
                            .right(px(-5.))
                            .w(px(DIRTY_DOT_PX))
                            .h(px(DIRTY_DOT_PX))
                            .rounded_full()
                            .bg(gold),
                    )
                }),
        )
        .child(
            div()
                .text_size(px(RAIL_LABEL_PX))
                .text_color(label_color)
                .whitespace_nowrap()
                .child(tool.label()),
        );

    object_menu(tool.menu_id(), button, move |_, cx| {
        menu::rail_item_menu(tool, &menu_app, cx)
    })
}
