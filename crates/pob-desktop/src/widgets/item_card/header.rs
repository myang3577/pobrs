//! The header of an item card: the 3-slice rarity art, the influence badges, the name lines, and
//! the influence chips.

use gpui::{
    AnyElement, Div, FontWeight, Hsla, InteractiveElement, IntoElement, ObjectFit, ParentElement,
    SharedString, Styled, StyledImage, div, img, prelude::FluentBuilder, px,
};
use pob_data_gen::assets::GameAssetManifest;
use pob_workbench::views::items::card::{ItemDisplay, flanking_badges, item_header_art_keys};

use crate::assets::asset_path;

/// Size of a flanking badge icon.
const BADGE_SIZE: f32 = 22.;
/// Height and width cap of a rarity separator.
const SEPARATOR_HEIGHT: f32 = 6.;
const SEPARATOR_MAX_WIDTH: f32 = 260.;

/// The resolved header slices and badges of a card.
pub(super) struct ItemHeaderSlices {
    left: SharedString,
    middle: SharedString,
    right: SharedString,
    height: f32,
    badges: (Option<SharedString>, Option<SharedString>),
}

/// The art of a card, when the manifest has it.
pub(super) struct CardArt {
    pub(super) header: Option<ItemHeaderSlices>,
    pub(super) separator: Option<SharedString>,
}

impl CardArt {
    pub(super) fn of(manifest: Option<&GameAssetManifest>, display: &ItemDisplay) -> Self {
        let Some(manifest) = manifest else {
            return Self {
                header: None,
                separator: None,
            };
        };
        let path = |key: &str| {
            manifest
                .ui_icons
                .get(key)
                .map(|rel| SharedString::from(asset_path(manifest.game, rel)))
        };
        let has_icon = |key: &str| manifest.ui_icons.contains_key(key);
        let art = item_header_art_keys(
            manifest.game,
            display.art_rarity,
            display.is_runic,
            has_icon,
        );
        let (left_badge, right_badge) =
            flanking_badges(manifest.game, &display.badge_markers, has_icon);
        let header = match (path(&art.left), path(&art.middle), path(&art.right)) {
            (Some(left), Some(middle), Some(right)) => Some(ItemHeaderSlices {
                left,
                middle,
                right,
                height: art.height,
                badges: (
                    left_badge.as_deref().and_then(path),
                    right_badge.as_deref().and_then(path),
                ),
            }),
            _ => None,
        };
        Self {
            header,
            separator: path(&art.separator),
        }
    }
}

/// A rarity separator bar.
pub(super) fn separator(path: SharedString) -> AnyElement {
    div()
        .w_full()
        .flex()
        .justify_center()
        .my(px(1.6))
        .child(
            img(path)
                .w_full()
                .max_w(px(SEPARATOR_MAX_WIDTH))
                .h(px(SEPARATOR_HEIGHT))
                .object_fit(ObjectFit::Contain),
        )
        .into_any_element()
}

fn title(display: &ItemDisplay) -> Div {
    div()
        .relative()
        .flex()
        .flex_col()
        .items_center()
        .min_w_0()
        .font_weight(FontWeight::SEMIBOLD)
        .child(div().text_size(px(15.)).child(display.name.clone()))
        .when_some(display.base_type.clone(), |el, base| {
            el.child(
                div()
                    .debug_selector(|| format!("item-card-base-{base}"))
                    .child(base),
            )
        })
        .when(!display.influences.is_empty(), |el| {
            el.child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_center()
                    .gap(px(4.))
                    .mt(px(4.))
                    .children(display.influences.iter().map(|influence| {
                        div()
                            .px(px(6.4))
                            .py(px(0.8))
                            .text_size(px(11.52))
                            .border_1()
                            .border_color(gpui::rgb(0xf2_f2_f2))
                            .text_color(gpui::rgb(0xf2_f2_f2))
                            .child(influence.clone())
                    })),
            )
        })
}

fn badge(path: Option<SharedString>, left: bool) -> Option<AnyElement> {
    let path = path?;
    let el = img(path)
        .relative()
        .flex_none()
        .size(px(BADGE_SIZE))
        .object_fit(ObjectFit::Contain);
    Some(if left { el.mr(px(6.4)) } else { el.ml(px(6.4)) }.into_any_element())
}

/// The header of the card in the rarity color `color`.
pub(super) fn render(
    display: &ItemDisplay,
    art: Option<&ItemHeaderSlices>,
    color: Hsla,
) -> AnyElement {
    let Some(art) = art else {
        return div()
            .pb(px(5.6))
            .text_color(color)
            .child(title(display))
            .into_any_element();
    };
    div()
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .min_h(px(art.height))
        .px(px(40.))
        .py(px(5.6))
        .overflow_hidden()
        .text_color(color)
        .child(
            img(art.middle.clone())
                .absolute()
                .inset_0()
                .size_full()
                .object_fit(ObjectFit::Fill),
        )
        .child(img(art.left.clone()).absolute().top_0().left_0().h_full())
        .child(img(art.right.clone()).absolute().top_0().right_0().h_full())
        .children(badge(art.badges.0.clone(), true))
        .child(title(display))
        .children(badge(art.badges.1.clone(), false))
        .into_any_element()
}
