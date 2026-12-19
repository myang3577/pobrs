//! Ctrl/Cmd+D on every tab: it shows or hides the stat changes of the previews, and a chip says
//! when they are hidden. The Tree tab has the toggle of the tree view; the other tabs share the
//! toggle of the items (upstream `PassiveTreeView` and `ItemsTab`). The build saves both.

use gpui::{AnyElement, App, Context, Window, div, prelude::*, px};
use rubigo::Theme;

use super::DesktopApp;
use crate::actions::ToggleStatDiffs;
use crate::session::SessionController;
use crate::tabs::TabId;
use crate::tabs::config::ConfigTab;
use crate::tabs::items::ItemsTab;
use crate::tabs::tree::TreeTab;
use crate::widgets::colors;
use rubigo::TextTooltip;

const CHIP_TOOLTIP: &str = "Show stat diffs again";

impl DesktopApp {
    pub(super) fn handle_toggle_stat_diffs(
        &mut self,
        _: &ToggleStatDiffs,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.has_open_modal(cx) && !crate::key_repeat::is_repeat(cx) {
            self.toggle_stat_diffs(cx);
        }
    }

    /// Shows or hides the stat changes of the active tab.
    fn toggle_stat_diffs(&mut self, cx: &mut Context<Self>) {
        match self.active_tab {
            Some(TabId::Tree) => self.tree.update(cx, TreeTab::toggle_show_diffs),
            Some(TabId::Items) => self.items.update(cx, ItemsTab::toggle_item_diffs),
            Some(TabId::Configuration) => self.config.update(cx, ConfigTab::toggle_diffs),
            _ => self
                .session
                .update(cx, SessionController::toggle_item_stat_differences),
        }
        cx.notify();
    }

    /// Whether the active tab shows stat changes. Without a build, they show.
    #[must_use]
    pub fn shows_stat_diffs(&self, cx: &App) -> bool {
        if self.active_tab == Some(TabId::Tree) {
            return self.tree.read(cx).diff.show_diffs();
        }
        self.session
            .read(cx)
            .build()
            .is_none_or(|build| build.view_state.show_item_stat_differences)
    }

    /// The `Diffs hidden (Ctrl+D)` chip at the bottom right while stat changes are hidden. A click
    /// shows them again.
    pub(super) fn render_diffs_hidden_chip(&self, cx: &Context<Self>) -> Option<AnyElement> {
        if self.shows_stat_diffs(cx) {
            return None;
        }
        let theme = Theme::get(cx);
        Some(
            div()
                .id("diffs-hidden-chip")
                .debug_selector(|| "diffs-hidden-chip".to_owned())
                .absolute()
                .right(px(12.))
                .bottom(px(12.))
                .px(px(8.))
                .py(px(3.))
                .bg(theme.colors.surface)
                .border_1()
                .border_color(colors::warn())
                .text_color(colors::warn())
                .text_size(px(11.))
                .opacity(0.85)
                .hover(|style| style.opacity(1.))
                .cursor_pointer()
                .tooltip(|_, cx| cx.new(|_| TextTooltip(CHIP_TOOLTIP.into())).into())
                .on_click(cx.listener(|this, _, _, cx| this.toggle_stat_diffs(cx)))
                .child("Diffs hidden (Ctrl+D)")
                .into_any_element(),
        )
    }
}
