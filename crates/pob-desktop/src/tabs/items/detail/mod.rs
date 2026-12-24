//! The right panel: the selected item with its upgrades, or the editor of the open item. Items
//! open by a double-click in a list, the `E` key over a slot, a paste, or the Edit button.

mod buttons;
mod editor;
mod menu;
mod selected;
mod selection;

use std::sync::Arc;

use gpui::{
    AnyElement, App, Context, Entity, Hsla, IntoElement, ParentElement, ScrollHandle, Styled, div,
    prelude::*, px,
};
use pob_data_gen::assets::GameAssetManifest;
use pob_session::assets::item_art::ItemArtSource;
use rubigo::{Panel, ScrollArea, ScrollAxes, Scrollbar, Theme};

pub(super) use self::editor::OpenControls;
use super::ItemsTab;
use super::layout::PageLayout;
use crate::assets::item_art::{ItemArtAsset, item_art_asset};
use crate::session::SessionController;

/// The asset manifest of the active game of `session`.
pub(super) fn game_manifest(
    session: &Entity<SessionController>,
    cx: &App,
) -> Option<Arc<GameAssetManifest>> {
    let session = session.read(cx);
    session
        .build_session()
        .assets()
        .game_asset_manifest(session.active_game())
        .ok()
        .flatten()
}

/// Resolves the art of an item of the active game of `session`.
pub(super) fn active_item_art(
    session: &Entity<SessionController>,
    source: ItemArtSource<'_>,
    cx: &App,
) -> Option<ItemArtAsset> {
    let session = session.read(cx);
    item_art_asset(session.build_session(), session.active_game(), source)
}

/// The box of the art of an item on the color `color` of its rarity.
pub(super) fn art_box(side: f32, color: Hsla, art: Option<AnyElement>, cx: &App) -> AnyElement {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(side))
        .rounded(Theme::get(cx).border.radius)
        .bg(color.opacity(0.09))
        .border_1()
        .border_color(color.opacity(0.38))
        .children(art)
        .into_any_element()
}

/// `panel` as high as the page: `body` scrolls, and `footer` stays in reach below it.
fn page_panel(
    panel: Panel,
    scroll: &ScrollHandle,
    body: impl IntoElement,
    footer: impl IntoElement,
    cx: &App,
) -> AnyElement {
    let theme = Theme::get(cx);
    panel
        .size_full()
        .child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(
                    div()
                        .scroll_area("detail-scroll", ScrollAxes::Vertical, scroll)
                        .debug_selector(|| "detail-scroll".to_owned())
                        .size_full()
                        .child(body),
                )
                .child(
                    Scrollbar::vertical("detail-scroll-y", scroll)
                        .overlay()
                        .auto_hide(),
                ),
        )
        .child(
            div()
                .flex_none()
                .pt(px(12.))
                .border_t_1()
                .border_color(theme.colors.hairline)
                .child(footer),
        )
        .into_any_element()
}

impl ItemsTab {
    /// The asset manifest of the active game.
    pub(super) fn manifest(&self, cx: &App) -> Option<Arc<GameAssetManifest>> {
        game_manifest(&self.session, cx)
    }

    /// Whether an item is open in the editor.
    pub(crate) fn is_editing(&self, cx: &App) -> bool {
        self.build(cx)
            .is_some_and(|build| build.display_item.is_some())
    }

    /// Scrolls the right panel to its top.
    pub(super) fn scroll_detail_to_top(&self, cx: &App) {
        let scroll = self.upgrades.read(cx).scroll();
        scroll.set_offset(gpui::Point::default());
    }

    /// Feedback of the last copy or paste.
    fn render_status(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let muted = Theme::get(cx).colors.text_muted;
        self.clipboard_status
            .clone()
            .map(|status| div().text_color(muted).child(status))
    }

    /// The right panel.
    pub(super) fn render_detail(
        &mut self,
        layout: PageLayout,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if let Some(item) = self.build(cx).and_then(|build| build.display_item.clone()) {
            self.upgrades
                .update(cx, super::upgrades::UpgradeBrowser::hide);
            return self.render_editor(&item, cx);
        }
        let scroll = self.upgrades.read(cx).scroll().clone();
        self.upgrades.update(cx, |upgrades, _| {
            upgrades.set_compact(layout.compact_list);
        });
        let panel = self.selection_panel(cx);
        let body = div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .pb(px(10.))
            .child(self.render_selected(cx))
            .child(self.upgrades.clone());
        let footer = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .children(self.render_status(cx))
            .child(self.render_footer(cx));
        page_panel(panel, &scroll, body, footer, cx)
    }
}
