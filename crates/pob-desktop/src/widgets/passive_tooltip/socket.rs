//! Jewel socket tooltip rendering (allocated sockets, socketed jewels, and compared jewels).

use std::sync::Arc;

use gpui::{AnyElement, Div, IntoElement, ParentElement, SharedString, Styled, div, px};
use pob_core::item::card::ItemCard;
use pob_data_gen::assets::GameAssetManifest;
use pob_session::{BuildSession, BuildView};
use rubigo::Theme;

use super::body::{render_start_distance, render_threshold_lines, section};
use super::notices::{render_compare_only_notice, render_hide_tips, render_warnings};
use super::{ComparedSocketState, PassiveTooltip, tooltip_frame};
use crate::assets::item_art::item_art_asset_path;
use crate::widgets::item_card::ItemCardView;

const SOCKET_JEWEL_TIP: &str = "Tip: Right click this socket to choose the jewel for this socket.";

/// The item card and art of a socketed jewel.
#[derive(Debug, Clone)]
pub struct JewelCardData {
    raw: String,
    card: Option<ItemCard>,
    item_art: Option<SharedString>,
    selected_variant: Option<u32>,
}

impl JewelCardData {
    /// Reads the jewel and its art from the build that sockets it.
    pub(crate) fn of(session: &BuildSession, build: &BuildView, id: u32) -> Option<Self> {
        let item = build
            .all_items
            .iter()
            .find(|item| item.id == id && item.is_jewel)?;
        Some(Self {
            raw: item.raw.clone(),
            card: build.item_cards.get(&id).cloned(),
            item_art: item_art_asset_path(session, build.game, item.into()),
            selected_variant: item.controls.selected_variant,
        })
    }
}

fn render_jewel_card(
    jewel: &JewelCardData,
    manifest: Option<&Arc<GameAssetManifest>>,
    radius: Option<[Option<f64>; 3]>,
) -> AnyElement {
    ItemCardView::new(jewel.raw.clone(), jewel.card.clone())
        .manifest(manifest.cloned())
        .item_art(jewel.item_art.clone())
        .radius_attributes(radius)
        .borderless()
        .into_any_element()
}

fn render_compared_jewel(tooltip: &PassiveTooltip, theme: &Theme) -> Option<AnyElement> {
    let jewel = match &tooltip.compared_socket {
        ComparedSocketState::None => return None,
        ComparedSocketState::Empty => {
            return Some(
                div()
                    .px(px(7.7))
                    .pb(px(3.5))
                    .child(
                        section(theme)
                            .text_color(theme.colors.text_muted)
                            .text_size(px(10.9))
                            .child("Compared build: (empty socket)"),
                    )
                    .into_any_element(),
            );
        }
        ComparedSocketState::Jewel(jewel) => jewel,
    };
    let own = tooltip.socketed_jewel.as_ref()?;
    if jewel.raw == own.raw && jewel.selected_variant == own.selected_variant {
        return None;
    }
    Some(
        div()
            .flex()
            .flex_col()
            .child(
                div().px(px(7.7)).pb(px(2.)).child(
                    section(theme)
                        .text_color(theme.colors.text_muted)
                        .text_size(px(10.9))
                        .child("Compared build:"),
                ),
            )
            .child(render_jewel_card(jewel, tooltip.manifest.as_ref(), None))
            .into_any_element(),
    )
}

/// Renders an allocated jewel socket tooltip, stopping after the jewel or empty socket details.
pub(super) fn render_allocated_socket(
    tooltip: &PassiveTooltip,
    can_edit: bool,
    theme: &Theme,
) -> Div {
    let manifest = tooltip.manifest.as_ref();
    let compared_jewel = match &tooltip.compared_socket {
        ComparedSocketState::Jewel(jewel) => Some(&**jewel),
        ComparedSocketState::None | ComparedSocketState::Empty => None,
    };
    let title: AnyElement = if let Some(jewel) = &tooltip.socketed_jewel {
        render_jewel_card(jewel, manifest, tooltip.radius_attributes)
    } else if let Some(jewel) = compared_jewel {
        render_jewel_card(jewel, manifest, None)
    } else {
        tooltip
            .render_header(&tooltip.node, theme)
            .into_any_element()
    };

    let mut body = div().px(px(7.7)).py(px(4.9));
    if tooltip.socketed_jewel.is_none() && compared_jewel.is_none() {
        if let Some((_, thresholds)) = render_threshold_lines(&tooltip.threshold_attributes, theme)
        {
            body = body.child(thresholds);
        }
        if let Some((_, dist)) = render_start_distance(tooltip.start_distance) {
            body = body.child(dist);
        }
    } else if let Some((_, dist)) = render_start_distance(tooltip.start_distance) {
        body = body.child(dist);
    }
    if can_edit {
        body = body.child(
            section(theme)
                .text_color(theme.colors.text_muted)
                .text_size(px(10.9))
                .child(SOCKET_JEWEL_TIP),
        );
    }
    if let Some((_, warn)) = render_warnings(tooltip.global_block.as_ref(), theme) {
        body = body.child(warn);
    }
    body = body.child(render_hide_tips(true, theme).1);

    tooltip_frame(theme)
        .child(title)
        .children(render_compared_jewel(tooltip, theme))
        .child(body)
}

fn render_compared_socket_with_footer(
    tooltip: &PassiveTooltip,
    footer: AnyElement,
    theme: &Theme,
) -> Option<Div> {
    let ComparedSocketState::Jewel(jewel) = &tooltip.compared_socket else {
        return None;
    };
    let body = div().px(px(7.7)).py(px(4.9)).child(footer);
    Some(
        tooltip_frame(theme)
            .child(render_jewel_card(jewel, tooltip.manifest.as_ref(), None))
            .child(body),
    )
}

/// Renders a compare-only socket that has a jewel in the compared build.
pub(super) fn render_compare_only_socket(tooltip: &PassiveTooltip, theme: &Theme) -> Option<Div> {
    render_compared_socket_with_footer(tooltip, render_compare_only_notice(theme).1, theme)
}

/// Renders an unallocated socket that has a jewel in the compared build.
pub(super) fn render_compared_unallocated_socket(
    tooltip: &PassiveTooltip,
    theme: &Theme,
) -> Option<Div> {
    render_compared_socket_with_footer(tooltip, render_hide_tips(true, theme).1, theme)
}
