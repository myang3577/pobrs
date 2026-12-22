//! [`KeywordHover`]: styled text that opens the popup of the keyword under the pointer.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, Bounds, DispatchPhase, Element, ElementId, GlobalElementId, Hitbox, HitboxBehavior,
    InspectorElementId, LayoutId, MouseMoveEvent, Pixels, StyledText, Window, size,
};
use pob_core::keywords::KeywordSpan;

use super::state;
use super::visual_lines::VisualLines;

/// The index in the spans of the keyword under the pointer, kept across frames.
type HoveredSpan = Rc<Cell<Option<usize>>>;

/// `text`, where moving the pointer onto one of `spans` opens its popup at `level`. GPUI's
/// `InteractiveText` takes each line as left-aligned and misses the keywords of centered text.
pub(super) struct KeywordHover {
    pub(super) id: ElementId,
    pub(super) text: StyledText,
    pub(super) level: usize,
    pub(super) spans: Arc<[KeywordSpan]>,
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
        window.insert_hitbox(bounds, HitboxBehavior::Normal)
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
        let layout = self.text.layout().clone();
        let align = window.text_style().text_align;
        let hitbox = hitbox.clone();
        let level = self.level;
        let spans = Arc::clone(&self.spans);
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble {
                return;
            }
            if !hitbox.is_hovered(window) || !state::hover_opens(event, cx) {
                hovered.set(None);
                return;
            }
            let lines = VisualLines::new(&layout, align);
            let index = lines.index_for_position(event.position);
            let span =
                index.and_then(|index| spans.iter().position(|span| span.range.contains(&index)));
            if hovered.replace(span) == span {
                return;
            }
            let Some(span) = span.and_then(|span| spans.get(span)) else {
                return;
            };
            let anchor = lines.range_bounds(&span.range).unwrap_or_else(|| {
                Bounds::new(event.position, size(Pixels::ZERO, layout.line_height()))
            });
            state::open_popup(level, &span.id, anchor, window, cx);
        });
        self.text
            .paint(None, inspector_id, bounds, &mut (), &mut (), window, cx);
    }
}
