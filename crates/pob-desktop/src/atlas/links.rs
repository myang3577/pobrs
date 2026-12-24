//! Exporting the active or selected Atlas loadout as an official `pathofexile.com` link (`PoE` 1)
//! or a `pobrs-atlas:` share code (`PoE` 2): the buttons at the end of the panel, `Mod+C`, and
//! per-loadout copy.

use gpui::{App, ClipboardItem, Context, IntoElement, ParentElement, Styled, div, prelude::*, px};
use pob_core::Game;
use rubigo::{Button, Theme};

use super::workspace::AtlasWorkspace;
use crate::tabs::tree::toolbar::panel::PANEL_PADDING;
use crate::widgets::context_menu::mod_key;

impl AtlasWorkspace {
    /// Encodes the active `PoE` 1 loadout as an official `pathofexile.com` atlas skill tree URL.
    #[must_use]
    pub fn active_loadout_url(&self, cx: &App) -> Option<Result<String, String>> {
        let index = self.controller.read(cx).snapshot()?.tree.active_loadout;
        self.loadout_url(index, cx)
    }

    /// Encodes the `PoE` 1 loadout at `index` as an official `pathofexile.com` atlas skill tree
    /// URL. Returns `None` for `PoE` 2 (GGG publishes no `PoE` 2 atlas link).
    #[must_use]
    pub fn loadout_url(&self, index: usize, cx: &App) -> Option<Result<String, String>> {
        let tree = &self.controller.read(cx).snapshot()?.tree;
        if tree.game != Game::Poe1 {
            return None;
        }
        let loadout = tree.loadouts.get(index)?;
        Some(loadout.encode_url().map_err(|err| err.to_string()))
    }

    /// Encodes the loadout at `index` as its shareable string: an official URL for `PoE` 1 or a
    /// `pobrs-atlas:` share code for `PoE` 2.
    #[must_use]
    pub fn loadout_share(&self, index: usize, cx: &App) -> Option<Result<String, String>> {
        let controller = self.controller.read(cx);
        let tree = &controller.snapshot()?.tree;
        match tree.game {
            Game::Poe1 => {
                let loadout = tree.loadouts.get(index)?;
                Some(loadout.encode_url().map_err(|err| err.to_string()))
            }
            Game::Poe2 => {
                tree.loadouts.get(index)?;
                Some(
                    controller
                        .session()
                        .export_loadout_code(index)
                        .map_err(|err| err.to_string()),
                )
            }
        }
    }

    /// Copies the official atlas link (`PoE` 1) or `pobrs-atlas:` share code (`PoE` 2) of the
    /// active loadout to the clipboard.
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

    /// Copies the share link or code of the active loadout when no canvas node is hovered and no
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

    /// Copies the share link (`PoE` 1) or `pobrs-atlas:` share code (`PoE` 2) of the loadout at
    /// `index` to the clipboard.
    pub fn copy_loadout_link(&self, index: usize, cx: &mut Context<Self>) {
        if let Some(Ok(text)) = self.loadout_share(index, cx) {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    /// Opens the official atlas link of the active `PoE` 1 loadout in the system browser.
    pub fn open_active_link(&self, cx: &mut Context<Self>) {
        if let Some(Ok(url)) = self.active_loadout_url(cx) {
            cx.open_url(&url);
        }
    }

    /// The end of the panel: `Copy link` and `Open on pathofexile.com` for `PoE` 1, or
    /// `Copy pobrs code` with a no-official-link note for `PoE` 2.
    pub(super) fn render_links_footer(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let game = self
            .controller
            .read(cx)
            .snapshot()
            .map_or(Game::Poe1, |snap| snap.tree.game);
        let footer = div()
            .flex()
            .flex_none()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .px(PANEL_PADDING)
            .py(px(10.))
            .border_t_1()
            .border_color(theme.colors.hairline);
        match game {
            Game::Poe1 => footer
                .child(Self::copy_share_button(
                    "atlas-copy-link",
                    "Copy link",
                    &format!("Copy official atlas link ({})", mod_key("C")),
                    cx,
                ))
                .child(
                    div().debug_selector(|| "atlas-open-url".to_owned()).child(
                        Button::new("atlas-open-url", "Open on pathofexile.com")
                            .primary()
                            .compact()
                            .text_size(theme.text.compact)
                            .tooltip("Open active loadout on pathofexile.com")
                            .on_click(cx.listener(|this, _, _, cx| this.open_active_link(cx))),
                    ),
                ),
            Game::Poe2 => footer
                .child(Self::copy_share_button(
                    "atlas-copy-code",
                    "Copy pobrs code",
                    &format!("Copy pobrs share code ({})", mod_key("C")),
                    cx,
                ))
                .child(
                    div()
                        .text_size(theme.text.compact)
                        .text_color(theme.colors.text_muted)
                        .child("No official PoE 2 link"),
                ),
        }
    }

    fn copy_share_button(
        id: &'static str,
        label: &'static str,
        tooltip: &str,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let button = Button::new(id, label)
            .compact()
            .text_size(Theme::get(cx).text.compact)
            .tooltip(tooltip.to_owned())
            .on_click(cx.listener(|this, _, _, cx| this.copy_active_link(cx)));
        div().debug_selector(move || id.to_owned()).child(button)
    }
}
