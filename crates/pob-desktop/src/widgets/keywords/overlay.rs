//! [`KeywordOverlay`]: the open keyword popups of a window, over its tooltips.

use gpui::{
    Anchor, AnyElement, App, Bounds, FontWeight, InteractiveElement, IntoElement, ParentElement,
    Pixels, RenderOnce, Styled, Window, anchored, deferred, div, px,
};
use pob_core::keywords::{Keyword, KeywordSpan, Segment};
use rubigo::{Theme, layers};

use super::state;
use super::text::KeywordText;
use crate::widgets::tooltip_box;

/// The paint priority of the first popup, over the tooltips that hold keywords. Each next popup
/// paints over the one before.
const POPUP_LAYER: usize = layers::TOOLTIP + 10;
/// The widest popup.
const POPUP_WIDTH: f32 = 360.;
/// The margin between a popup and the window edges.
const WINDOW_MARGIN: f32 = 4.;

/// The open keyword popups of the window, each below the keyword that opened it. Render it once at
/// the root of the window.
#[derive(IntoElement, Default)]
pub struct KeywordOverlay;

impl RenderOnce for KeywordOverlay {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let popups = state::open_popups(window, cx).map(|(glossary, popups)| {
            popups
                .iter()
                .enumerate()
                .filter_map(|(depth, popup)| {
                    let keyword = glossary.get(&popup.id)?;
                    Some(render_popup(depth, keyword, popup.anchor, cx))
                })
                .collect::<Vec<_>>()
        });
        div().children(popups.into_iter().flatten())
    }
}

/// The popup at `depth` of `keyword`, below `anchor` and inside the window.
fn render_popup(depth: usize, keyword: &Keyword, anchor: Bounds<Pixels>, cx: &App) -> AnyElement {
    let (text, links) = description(keyword);
    let card = tooltip_box(cx)
        .debug_selector(move || format!("keyword-popup-{depth}"))
        .max_w(px(POPUP_WIDTH))
        .flex()
        .flex_col()
        .gap(px(3.))
        .text_left()
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(Theme::get(cx).colors.text)
                .child(keyword.name.clone()),
        )
        .child(
            div()
                .debug_selector(move || format!("keyword-popup-{depth}-description"))
                .child(KeywordText::links(
                    ("keyword-popup-description", depth),
                    text,
                    depth + 1,
                    links,
                )),
        );
    deferred(
        anchored()
            .position(anchor.bottom_left())
            .anchor(Anchor::TopLeft)
            .snap_to_window_with_margin(px(WINDOW_MARGIN))
            .child(div().occlude().child(card)),
    )
    .with_priority(POPUP_LAYER + depth)
    .into_any_element()
}

/// The text of the description of `keyword`, and its links.
fn description(keyword: &Keyword) -> (String, Vec<KeywordSpan>) {
    let mut text = String::new();
    let mut links = Vec::new();
    for segment in &keyword.segments {
        match segment {
            Segment::Text(part) => text.push_str(part),
            Segment::Link { id, label } => {
                let start = text.len();
                text.push_str(label);
                links.push(KeywordSpan {
                    range: start..text.len(),
                    id: id.clone(),
                });
            }
        }
    }
    (text, links)
}
