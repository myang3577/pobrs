//! [`KeywordHover`]: styled text that underlines its keywords with dots. While Alt is held, it
//! opens the popup of the keyword under the pointer, and a click pins it.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, Bounds, DispatchPhase, Element, ElementId, GlobalElementId, Hitbox, HitboxBehavior, Hsla,
    InspectorElementId, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point,
    StyledText, TextAlign, TextLayout, Window, fill, size,
};
use pob_core::keywords::KeywordSpan;

use super::pin::{self, PopupPress, PopupPresses};
use super::visual_lines::VisualLines;
use super::{state, underline};

/// The index in the spans of the keyword under the pointer, kept across frames.
type HoveredSpan = Rc<Cell<Option<usize>>>;

/// `text`, where moving the pointer with Alt onto one of `spans` opens its popup at `level`. GPUI's
/// `InteractiveText` takes each line as left-aligned and misses the keywords of centered text.
pub(super) struct KeywordHover {
    pub(super) id: ElementId,
    pub(super) text: StyledText,
    pub(super) level: usize,
    pub(super) spans: Arc<[KeywordSpan]>,
    /// The color of the underline of each span; `None` takes the color of the text style.
    pub(super) colors: Arc<[Option<Hsla>]>,
    /// The presses of the popup that holds the text, which handle an Alt+click on its links. `None`
    /// for the text of the window.
    pub(super) presses: Option<PopupPresses>,
}

/// The laid-out text of a [`KeywordHover`] and its keywords, as its mouse listeners need them.
#[derive(Clone)]
pub(super) struct HoverText {
    layout: TextLayout,
    align: TextAlign,
    spans: Arc<[KeywordSpan]>,
}

impl HoverText {
    /// The index of the keyword at `position`, with the bounds of its text on its first line.
    pub(super) fn span_at(&self, position: Point<Pixels>) -> Option<(usize, Bounds<Pixels>)> {
        let lines = VisualLines::new(&self.layout, self.align);
        let index = lines.index_for_position(position)?;
        let at = self
            .spans
            .iter()
            .position(|span| span.range.contains(&index))?;
        let anchor = lines
            .range_bounds(&self.spans[at].range)
            .unwrap_or_else(|| {
                Bounds::new(position, size(Pixels::ZERO, self.layout.line_height()))
            });
        Some((at, anchor))
    }

    /// The keyword id of the span `at`.
    pub(super) fn span_id(&self, at: usize) -> &str {
        &self.spans[at].id
    }
}

impl Element for KeywordHover {
    type RequestLayoutState = ();
    type PrepaintState = Hitbox;

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn request_layout(
        &mut self,
        _global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        self.text.request_layout(None, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        _global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Hitbox {
        self.text
            .prepaint(None, inspector_id, bounds, &mut (), window, cx);
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        if let Some(presses) = &self.presses {
            let text = HoverText {
                layout: self.text.layout().clone(),
                align: window.text_style().text_align,
                spans: Arc::clone(&self.spans),
            };
            presses.borrow_mut().push((
                hitbox.clone(),
                PopupPress::Link {
                    text,
                    level: self.level,
                },
            ));
        }
        hitbox
    }

    fn paint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        hitbox: &mut Hitbox,
        window: &mut Window,
        cx: &mut App,
    ) {
        let hovered = global_id.map_or_default(|id| {
            window.with_element_state::<HoveredSpan, _>(id, |hovered, _| {
                let hovered = hovered.unwrap_or_default();
                (Rc::clone(&hovered), hovered)
            })
        });
        // The keywords show also while Alt is up, when a hover opens nothing. Alt then opens the
        // popup of the link under the pointer on the next move.
        if !state::is_inspecting(window, cx) {
            hovered.set(None);
        }
        let text = HoverText {
            layout: self.text.layout().clone(),
            align: window.text_style().text_align,
            spans: Arc::clone(&self.spans),
        };
        listen_hover(text.clone(), hitbox.clone(), self.level, hovered, window);
        if self.presses.is_none() {
            listen_pin(text.clone(), hitbox.clone(), self.level, window);
        }
        self.text
            .paint(None, inspector_id, bounds, &mut (), &mut (), window, cx);
        paint_underlines(&text, &self.colors, window);
    }
}

/// Opens the popup of the keyword that the pointer moves onto.
fn listen_hover(
    text: HoverText,
    hitbox: Hitbox,
    level: usize,
    hovered: HoveredSpan,
    window: &mut Window,
) {
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble {
            return;
        }
        if !hitbox.is_hovered(window)
            || !state::hover_opens(event, cx)
            || !state::is_inspecting(window, cx)
        {
            hovered.set(None);
            return;
        }
        let found = text.span_at(event.position);
        let span = found.map(|(at, _)| at);
        if hovered.replace(span) == span {
            return;
        }
        if let Some((at, anchor)) = found {
            state::open_popup(level, &text.spans[at].id, anchor, window, cx);
        }
    });
}

/// Pins the popup of the keyword of the window text under an Alt+click. The click does not reach
/// the elements under the text.
fn listen_pin(text: HoverText, hitbox: Hitbox, level: usize, window: &mut Window) {
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble
            || event.button != MouseButton::Left
            || !hitbox.is_hovered(window)
            || !state::is_inspecting(window, cx)
        {
            return;
        }
        let Some((at, anchor)) = text.span_at(event.position) else {
            return;
        };
        pin::pin_keyword(
            level,
            &text.spans[at].id,
            anchor,
            event.position,
            window,
            cx,
        );
        cx.stop_propagation();
    });
}

/// Draws the dotted underline of each keyword of `text` in its color.
fn paint_underlines(text: &HoverText, colors: &[Option<Hsla>], window: &mut Window) {
    let lines = VisualLines::new(&text.layout, text.align);
    let text_color = window.text_style().color;
    for (span, color) in text.spans.iter().zip(colors) {
        let color = color.unwrap_or(text_color);
        for (origin, width) in lines.underlines(&span.range) {
            for dot in underline::dots(origin, width) {
                window.paint_quad(fill(dot, color));
            }
        }
    }
}
