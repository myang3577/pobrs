//! [`KeywordOverlay`]: the open and pinned keyword popups of a window, over its tooltips.

use std::rc::Rc;

use gpui::{
    Anchor, AnyElement, App, Bounds, DispatchPhase, Div, FontWeight, HitboxBehavior,
    InteractiveElement, IntoElement, MouseButton, MouseMoveEvent, MouseUpEvent, ParentElement,
    Pixels, Point, RenderOnce, SharedString, Styled, Window, anchored, canvas, deferred, div, px,
};
use pob_core::keywords::{Keyword, KeywordSpan, Segment};
use rubigo::{Icon, IconName, Theme, layers};

use super::pin::{self, PopupPress, PopupPresses};
use super::state;
use super::text::KeywordText;
use crate::widgets::tooltip_box;

/// The paint priority of the first pinned popup, over the tooltips that hold keywords. Each next
/// pinned popup paints over the one before. Tooltips are the top layer, so popups can stack
/// without a limit.
const PIN_LAYER: usize = layers::TOOLTIP + 1;
/// The widest popup.
const POPUP_WIDTH: f32 = 360.;
/// The margin between a popup and the window edges.
const WINDOW_MARGIN: f32 = 4.;
/// The size of the close icon of a pinned popup.
const CLOSE_SIZE: f32 = 12.;

/// The open popups of the window, each below the keyword that opened it, and its pinned popups.
/// Render it once at the root of the window.
#[derive(IntoElement, Default)]
pub struct KeywordOverlay;

impl RenderOnce for KeywordOverlay {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let presses = pin::frame_presses(window, cx);
        let pinned = pin::pinned(window, cx);
        // The open popups paint over the pinned popups, each next over the one before.
        let popup_layer = PIN_LAYER + pinned.len();
        let pins = state::glossary(window, cx).map(|glossary| {
            pinned
                .into_iter()
                .enumerate()
                .filter_map(|(index, popup)| {
                    let card = match &popup.card {
                        Some(card) => pinned_tooltip(index, &popup.id, card(window, cx)?),
                        None => pinned_keyword(index, glossary.get(&popup.id)?, cx),
                    };
                    Some(render_pin(index, card, popup.origin, &presses, cx))
                })
                .collect::<Vec<_>>()
        });
        let popups = state::open_popups(window, cx).map(|(glossary, popups)| {
            popups
                .iter()
                .enumerate()
                .filter_map(|(depth, popup)| {
                    let keyword = glossary.get(&popup.id)?;
                    let layer = popup_layer + depth;
                    Some(render_popup(
                        depth,
                        layer,
                        keyword,
                        popup.anchor,
                        &presses,
                        cx,
                    ))
                })
                .collect::<Vec<_>>()
        });
        div()
            .children(pins.into_iter().flatten())
            .children(popups.into_iter().flatten())
            .children(pin::is_dragging(window, cx).then(drag_listener))
    }
}

/// The open popup at `depth` of `keyword`, below `anchor` and inside the window, with the paint
/// priority `layer`. A press pins it.
fn render_popup(
    depth: usize,
    layer: usize,
    keyword: &Keyword,
    anchor: Bounds<Pixels>,
    presses: &PopupPresses,
    cx: &App,
) -> AnyElement {
    let card = popup_card(
        keyword,
        depth + 1,
        format!("keyword-popup-{depth}").into(),
        cx,
    );
    let area = press_area(presses, PopupPress::Pin(depth), None);
    deferred(
        anchored()
            .position(anchor.bottom_left())
            .anchor(Anchor::TopLeft)
            .snap_to_window_with_margin(px(WINDOW_MARGIN))
            .child(div().occlude().relative().child(card).child(area)),
    )
    .with_priority(layer)
    .into_any_element()
}

/// The card of the pinned popup `index` of `keyword`, with room for the close button.
fn pinned_keyword(index: usize, keyword: &Keyword, cx: &App) -> AnyElement {
    popup_card(keyword, 0, format!("keyword-pin-{index}").into(), cx)
        .pr(px(9. + CLOSE_SIZE))
        .into_any_element()
}

/// The `card` of the pinned tooltip `id`, which is the pinned popup `index`. The id keeps the
/// element ids of the card apart from those of the live tooltip.
fn pinned_tooltip(index: usize, id: &str, card: AnyElement) -> AnyElement {
    div()
        .id(SharedString::from(id.to_owned()))
        .debug_selector(move || format!("tooltip-pin-{index}"))
        .child(card)
        .into_any_element()
}

/// The pinned popup `index`, the `card` at `origin`, inside the window. A press drags it.
fn render_pin(
    index: usize,
    card: AnyElement,
    origin: Point<Pixels>,
    presses: &PopupPresses,
    cx: &App,
) -> AnyElement {
    let theme = Theme::get(cx);
    let close = div()
        .debug_selector(move || format!("keyword-pin-{index}-close"))
        .absolute()
        .top(px(4.))
        .right(px(4.))
        .cursor_pointer()
        .bg(theme.colors.surface)
        .child(
            Icon::new(IconName::X)
                .size(px(CLOSE_SIZE))
                .color(theme.colors.text_muted),
        )
        .child(press_area(presses, PopupPress::Close(index), None));
    let card = div().relative().cursor_grab().child(card).child(close);
    let area = press_area(presses, PopupPress::Drag(index), Some(index));
    deferred(
        anchored()
            .position(origin)
            .anchor(Anchor::TopLeft)
            .snap_to_window_with_margin(px(WINDOW_MARGIN))
            .child(div().occlude().relative().child(card).child(area)),
    )
    .with_priority(PIN_LAYER + index)
    .into_any_element()
}

/// An area over its positioned parent where a press does `press`. With `pin`, it records where the
/// pinned popup `pin` draws.
fn press_area(presses: &PopupPresses, press: PopupPress, pin: Option<usize>) -> AnyElement {
    let presses = Rc::clone(presses);
    canvas(
        move |bounds, window, cx| {
            let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
            presses.borrow_mut().push((hitbox, press));
            if let Some(index) = pin {
                pin::record_drawn(index, bounds, window, cx);
            }
        },
        |_, (), _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// The card of `keyword` on a page. `selector` names the card for tests.
pub(crate) fn keyword_card(keyword: &Keyword, selector: &'static str, cx: &App) -> Div {
    popup_card(keyword, 0, selector.into(), cx)
}

/// The card of a popup of `keyword`, whose links open popups at `level`. `selector` names the
/// card for tests, and `{selector}-description` its description.
fn popup_card(keyword: &Keyword, level: usize, selector: SharedString, cx: &App) -> Div {
    let (text, links) = description(keyword);
    let description_selector = SharedString::from(format!("{selector}-description"));
    let text_id = SharedString::from(format!("{selector}-text"));
    tooltip_box(cx)
        .debug_selector(move || selector.to_string())
        .font_family(Theme::get(cx).text.game_family.clone())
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
                .debug_selector(move || description_selector.to_string())
                .child(KeywordText::links(text_id, text, level, links)),
        )
}

/// Follows the pointer while a pinned popup is dragged, also outside the popup.
fn drag_listener() -> AnyElement {
    canvas(
        |_, _, _| (),
        |_, (), window, _| {
            window.on_mouse_event(|event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                if event.pressed_button == Some(MouseButton::Left) {
                    pin::drag_to(event.position, window, cx);
                } else {
                    pin::end_drag(window, cx);
                }
            });
            window.on_mouse_event(|event: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble && event.button == MouseButton::Left {
                    pin::end_drag(window, cx);
                }
            });
        },
    )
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
