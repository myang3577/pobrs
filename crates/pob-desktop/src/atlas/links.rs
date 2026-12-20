//! Exporting the active or selected Atlas loadout as an official `pathofexile.com` link:
//! sidebar footer buttons (`Copy link`, `Open on pathofexile.com`), `Mod+C`, and per-loadout copy.

use gpui::{App, ClipboardItem, Context, IntoElement, ParentElement, Styled, div, prelude::*, px};
use rubigo::{Button, Theme};

use super::workspace::AtlasWorkspace;
use crate::widgets::context_menu::mod_key;

impl AtlasWorkspace {
    /// Encodes the active loadout as an official `pathofexile.com` atlas skill tree URL.
    #[must_use]
    pub fn active_loadout_url(&self, cx: &App) -> Option<Result<String, String>> {
        let index = self.controller.read(cx).snapshot()?.tree.active_loadout;
        self.loadout_url(index, cx)
    }

    /// Encodes the loadout at `index` as an official `pathofexile.com` atlas skill tree URL.
    #[must_use]
    pub fn loadout_url(&self, index: usize, cx: &App) -> Option<Result<String, String>> {
        let loadout = self
            .controller
            .read(cx)
            .snapshot()?
            .tree
            .loadouts
            .get(index)?;
        Some(loadout.encode_url().map_err(|err| err.to_string()))
    }

    /// Copies the official atlas link of the active loadout to the clipboard.
    pub fn copy_active_link(&self, cx: &mut Context<Self>) {
        if let Some(index) = self
            .controller
            .read(cx)
            .snapshot()
            .map(|snap| snap.tree.active_loadout)
        {
            self.copy_loadout_link(index, cx);
        }
    }

    /// Copies the official atlas link of the active loadout when no canvas node is hovered and no
    /// dialog is open.
    pub fn copy_active_link_if_unhovered(&self, cx: &mut Context<Self>) {
        if self.has_open_modal() {
            return;
        }
        if self
            .canvas
            .as_ref()
            .is_some_and(|canvas| canvas.read(cx).hovered_node().is_some())
        {
            return;
        }
        self.copy_active_link(cx);
    }

    /// Copies the official atlas link of the loadout at `index` to the clipboard.
    pub fn copy_loadout_link(&self, index: usize, cx: &mut Context<Self>) {
        if let Some(Ok(url)) = self.loadout_url(index, cx) {
            cx.write_to_clipboard(ClipboardItem::new_string(url));
        }
    }

    /// Opens the official atlas link of the active loadout in the system browser.
    pub fn open_active_link(&self, cx: &mut Context<Self>) {
        if let Some(Ok(url)) = self.active_loadout_url(cx) {
            cx.open_url(&url);
        }
    }

    /// Sidebar footer with `Copy link` and `Open on pathofexile.com` for the active loadout.
    pub(super) fn render_links_footer(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let has_doc = self.controller.read(cx).has_document();
        let copy_tooltip = format!("Copy official atlas link ({})", mod_key("C"));

        div()
            .flex()
            .flex_none()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .px(px(10.))
            .py(px(8.))
            .border_t_1()
            .border_color(theme.colors.hairline)
            .child(
                div().debug_selector(|| "atlas-copy-link".to_owned()).child(
                    Button::new("atlas-copy-link", "Copy link")
                        .compact()
                        .text_size(theme.text.compact)
                        .tooltip(copy_tooltip)
                        .disabled(!has_doc)
                        .on_click(cx.listener(|this, _, _, cx| this.copy_active_link(cx))),
                ),
            )
            .child(
                div().debug_selector(|| "atlas-open-url".to_owned()).child(
                    Button::new("atlas-open-url", "Open on pathofexile.com")
                        .compact()
                        .text_size(theme.text.compact)
                        .tooltip("Open active loadout on pathofexile.com")
                        .disabled(!has_doc)
                        .on_click(cx.listener(|this, _, _, cx| this.open_active_link(cx))),
                ),
            )
    }
}
